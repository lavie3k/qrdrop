// QRDrop Receiver app (rebranded qbeam receiver): camera preview, live progress, passphrase prompt, save to Downloads/QRDrop.
// Decoding runs off the main thread: Scanner (camera thread) → Receiver (its own thread) → UI state (main thread).
package dev.qbeam.app

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.view.PreviewView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import dev.qbeam.core.QBeamException
import dev.qbeam.core.Receiver
import dev.qbeam.core.Trial
import java.util.concurrent.Executors

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme(colorScheme = darkColorScheme()) { ReceiverScreen() } }
    }
}

/** UI state, written only on the main thread. */
class UiState {
    var status by mutableStateOf("Hướng camera vào các mã QR trên màn hình máy gửi.")
    var progress by mutableStateOf<Float?>(null)
    var hint by mutableStateOf<String?>(null)
    var notice by mutableStateOf<String?>(null)
    var needsPassphrase by mutableStateOf(false)
    var saved by mutableStateOf<Pair<String, Uri>?>(null)
    var stats by mutableStateOf("")
    var counter by mutableStateOf<String?>(null)   // "5 of 10 free transfers used"
    var paywall by mutableStateOf(false)           // free transfers used up and not unlocked
    var price by mutableStateOf<String?>(null)
}

/** Trial counters in SharedPreferences (survive app updates, so beta testers keep their free unlock). */
class PrefsStore(context: Context) : Trial.Store {
    private val prefs = context.getSharedPreferences("trial", Context.MODE_PRIVATE)
    override fun getInt(key: String) = prefs.getInt(key, 0)
    override fun putInt(key: String, value: Int) = prefs.edit().putInt(key, value).apply()
    override fun getBoolean(key: String) = prefs.getBoolean(key, false)
    override fun putBoolean(key: String, value: Boolean) = prefs.edit().putBoolean(key, value).apply()
}

/** Owns the Receiver on a single background thread and publishes UiState updates to the main thread. */
class Controller(private val context: Context, private val ui: UiState) {
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private val receiver = Receiver()
    private val startedAt = HashMap<Long, Long>()   // session id -> first code seen (for speed and time left)
    private var pending: Receiver.Session? = null  // complete but waiting for a passphrase
    private var lastUi = 0L
    private val trial = Trial(PrefsStore(context), enabled = BuildConfig.TRIAL)
    private val billing = if (trial.enabled) Billing(context,
        onOwned = { owned -> trial.setPurchased(owned); publishTrial() },
        onPrice = { p -> main.post { ui.price = p } },
        onError = { m -> main.post { ui.notice = m } },
    ).also { it.connect() } else null

    init { publishTrial() }

    private fun publishTrial() {
        val counter = trial.counterText()
        val paywall = !trial.canStart(sessionInProgress = false)
        main.post { ui.counter = counter; ui.paywall = paywall }
    }

    fun buy(activity: android.app.Activity) = billing?.buy(activity)
    fun restore() = billing?.refresh()

    fun onStats(s: Scanner.Stats) {
        val text = s.summary
        main.post { ui.stats = text }
    }

    fun onCodes(codes: List<ByteArray>) = worker.execute {
        val current = receiver.session
        // Free transfers used up: don't start a new one (a transfer already under way always finishes).
        if (!trial.canStart(sessionInProgress = current != null && !current.finished && current.progress > 0)) return@execute
        var complete: Receiver.Session? = null
        var notice: String? = null
        for (c in codes) {
            when (val e = receiver.onCode(c)) {
                is Receiver.Event.Complete -> complete = e.session
                is Receiver.Event.Notice -> notice = e.message
                else -> {}
            }
        }
        val now = System.currentTimeMillis()
        val session = receiver.session
        if (session != null) startedAt.getOrPut(session.id) { now }
        if (complete == null && now - lastUi < 250) return@execute // ~4 UI updates a second is plenty
        lastUi = now
        val rate = receiver.catchRate()
        val elapsed = session?.let { (now - startedAt.getValue(it.id)) / 1000.0 } ?: 0.0
        main.post {
            if (notice != null && (session == null || session.progress == 0.0)) ui.notice = notice
            if (session != null && !session.finished && ui.saved == null && !ui.needsPassphrase) {
                ui.progress = session.progress.toFloat()
                ui.status = "Đang nhận ${size(session.L.toLong())}${if (session.encrypted) " (đã mã hóa)" else ""}: " +
                    "${(session.progress * 100).toInt()}%" + rateText(session, elapsed)
                ui.hint = if (rate != null && rate < 0.5) "Chỉ bắt được ${(rate * 100).toInt()}% số mã. Hãy lại gần để mã chiếm đầy " +
                    "khung hình, giữ yên và tránh lóa. Nếu vẫn thấp, chuyển máy gửi sang tốc độ “an toàn”." else null
                if (session.progress > 0) ui.notice = null
            }
        }
        complete?.let { finish(it, null) }
    }

    fun submitPassphrase(pass: String) = worker.execute { pending?.let { finish(it, pass) } }

    fun reset() = worker.execute {
        receiver.reset()
        pending = null
        main.post {
            ui.saved = null; ui.progress = null; ui.hint = null; ui.notice = null; ui.needsPassphrase = false
            ui.status = "Sẵn sàng nhận tệp tiếp theo. Hướng camera vào máy gửi."
        }
    }

    private fun finish(s: Receiver.Session, pass: String?) {
        try {
            val saved = receiver.finish(s, pass)
            val uri = Saver.save(context, saved.filename, saved.bytes)
            pending = null
            val took = took(s)
            trial.onSaved()
            publishTrial()
            main.post {
                ui.needsPassphrase = false; ui.hint = null; ui.progress = 1f
                ui.saved = saved.filename to uri
                ui.status = "Đã lưu ${saved.filename} (${size(saved.bytes.size.toLong())}) vào Downloads/QRDrop$took."
            }
        } catch (e: QBeamException) {
            when (e.reason) {
                "passphrase" -> { pending = s; main.post { ui.needsPassphrase = true; ui.status = "Đã nhận tệp mã hóa. Nhập mật khẩu hiển thị trên terminal của máy gửi." } }
                "auth" -> { pending = s; main.post { ui.needsPassphrase = true; ui.status = "Sai mật khẩu (hoặc dữ liệu bị hỏng). Hãy thử lại." } }
                else -> main.post { ui.notice = e.message ?: e.reason; ui.progress = null }
            }
        } catch (e: Exception) {
            main.post { ui.notice = "Không thể lưu: ${e.message}" }
        }
    }

    /** " in 28 s at 271 KB/s": from the first code to the last needed one (not passphrase typing), counting the
     *  bytes on screen (compressed). */
    private fun took(s: Receiver.Session): String {
        val sec = ((s.completedAt ?: System.currentTimeMillis()) - s.started) / 1000.0
        return if (sec < 0.5) "" else " trong ${sec.toInt()} giây với tốc độ ${size((s.L / sec).toLong())}/s"
    }

    private fun rateText(s: Receiver.Session, elapsedSec: Double): String {
        if (elapsedSec < 0.5 || s.progress <= 0) return ""
        val rate = s.L * s.progress / elapsedSec
        return " · ${size(rate.toLong())}/s · còn khoảng ${(s.L * (1 - s.progress) / rate).toInt()} giây"
    }

    fun shutdown() {
        worker.shutdown()
        billing?.close()
    }
}

fun size(b: Long) = if (b >= 1 shl 20) "%.1f MB".format(b / 1048576.0) else "${maxOf(1, b / 1024)} KB"

@Composable
fun ReceiverScreen() {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val ui = remember { UiState() }
    var granted by remember {
        mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED)
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted = it }
    val controller = remember { Controller(context.applicationContext, ui) }
    var passphrase by remember { mutableStateOf("") }

    Column(
        // Android 15 draws apps edge to edge: keep content clear of the status and navigation bars.
        Modifier.fillMaxSize().background(Color(0xFF111111)).safeDrawingPadding().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("QRDrop", color = Color.White, fontSize = 22.sp)
        if (!granted) {
            Text("QRDrop đọc mã trên màn hình máy gửi bằng camera của bạn. Không có dữ liệu nào rời khỏi điện thoại.", color = Color(0xFFBBBBBB))
            Button(onClick = { ask.launch(Manifest.permission.CAMERA) }) { Text("Cho phép camera") }
            CreditFooter()
            return@Column
        }
        val scanner = remember { Scanner(controller::onCodes, controller::onStats) }
        DisposableEffect(Unit) { onDispose { scanner.shutdown(); controller.shutdown() } }
        Box(Modifier.fillMaxWidth().aspectRatio(3f / 4f).clip(RoundedCornerShape(12.dp)).background(Color.Black)) {
            AndroidView(factory = { ctx -> PreviewView(ctx).also { scanner.bind(owner, it) } }, modifier = Modifier.fillMaxSize())
        }
        if (ui.paywall && ui.saved == null && !ui.needsPassphrase) {
            Paywall(ui.price, onUnlock = { (context as? android.app.Activity)?.let(controller::buy) }, onRestore = controller::restore)
        } else {
            Text(ui.status, color = Color.White, fontSize = 15.sp)
        }
        ui.progress?.let { p -> LinearProgressIndicator(progress = { p }, modifier = Modifier.fillMaxWidth()) }
        ui.hint?.let { Banner(it, Color(0xFF3D3210), Color(0xFFFFE08A)) }
        ui.notice?.let { Banner(it, Color(0xFF4A1414), Color(0xFFFFB3B3)) }
        if (ui.needsPassphrase) {
            OutlinedTextField(
                value = passphrase, onValueChange = { passphrase = it }, label = { Text("Mật khẩu") }, singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password), modifier = Modifier.fillMaxWidth(),
            )
            Button(onClick = { controller.submitPassphrase(passphrase) }) { Text("Giải mã") }
        }
        ui.saved?.let { (name, uri) ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = {
                    context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(Saver.mimeOf(name))
                        .putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), name))
                }) { Text("Chia sẻ") }
                OutlinedButton(onClick = {
                    runCatching {
                        context.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, Saver.mimeOf(name))
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
                    }
                }) { Text("Mở") }
                OutlinedButton(onClick = { passphrase = ""; controller.reset() }) { Text("Tệp tiếp theo") }
            }
        }
        ui.counter?.takeIf { !ui.paywall }?.let { Text(it, color = Color(0xFFBBBBBB), fontSize = 13.sp) }
        Text(ui.stats, color = Color(0xFF777777), fontSize = 11.sp)
        CreditFooter()
    }
}

@Composable
fun CreditFooter() {
    Column(
        Modifier.fillMaxWidth().padding(top = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(Color(0xFF263434)))
        Box(
            Modifier.clip(RoundedCornerShape(999.dp))
                .background(Color(0xFF102C2B))
                .padding(horizontal = 14.dp, vertical = 6.dp),
        ) {
            Text("secviva.com", color = Color(0xFF5CE1D2), fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

@Composable
fun Paywall(price: String?, onUnlock: () -> Unit, onRestore: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Bạn đã dùng hết ${Trial.FREE_TRANSFERS} lượt miễn phí.", color = Color.White, fontSize = 17.sp)
        Text("Mở khóa không giới hạn lượt nhận với một lần thanh toán. Không đăng ký định kỳ, ứng dụng vẫn hoạt động ngoại tuyến.",
            color = Color(0xFFBBBBBB), fontSize = 14.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = onUnlock) { Text(if (price != null) "Mở khóa với $price" else "Mở khóa") }
            OutlinedButton(onClick = onRestore) { Text("Khôi phục giao dịch") }
        }
        Text("Hoặc dùng trình nhận web miễn phí: mở qbeam.dev/r trong Chrome.", color = Color(0xFF999999), fontSize = 13.sp)
    }
}

@Composable
fun Banner(text: String, bg: Color, fg: Color) {
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).background(bg).padding(10.dp)) { Text(text, color = fg, fontSize = 13.sp) }
}
