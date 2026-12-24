// QRDrop Receiver (qbeam protocol v3). Camera -> decode workers -> fountain decoder -> verified file.
// Based on qbeam (Apache-2.0). QBeam3 (qbeam3.js) is inlined before this script; the worker source and WASM
// are inlined as data blocks.
(function () {
  "use strict";

  var $ = function (id) { return document.getElementById(id); };
  var video = $("video"), statusEl = $("status"), errorEl = $("error"), bar = $("progressBar");
  var STALE_MS = 3000;

  function setStatus(t) { statusEl.textContent = t; }
  function setError(t) { errorEl.textContent = t || ""; errorEl.style.display = t ? "block" : "none"; }
  function kb(bytes) { return bytes >= 1048576 ? (bytes / 1048576).toFixed(1) + " MB" : Math.max(1, Math.round(bytes / 1024)) + " KB"; }
  function b64ToBytes(b64) {
    var s = atob(b64.trim()), out = new Uint8Array(s.length);
    for (var i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return out;
  }
  function hex(buf) {
    var b = new Uint8Array(buf), s = "";
    for (var i = 0; i < b.length; i++) s += b[i].toString(16).padStart(2, "0");
    return s;
  }

  // ---- Decode workers ----
  var NW = Math.max(1, Math.min(4, (navigator.hardwareConcurrency || 4) - 1));
  var workers = [], busy = [], path = window.VideoFrame ? "yplane" : "canvas";
  var workerUrl = URL.createObjectURL(new Blob(
    [$("zxing-src").textContent, "\n", $("worker-src").textContent], { type: "text/javascript" }));
  var wasm = b64ToBytes($("zxing-wasm").textContent).buffer;
  for (var i = 0; i < NW; i++) {
    var w = new Worker(workerUrl);
    w.onmessage = onWorkerMessage.bind(null, i);
    w.postMessage({ type: "init", wasm: wasm.slice(0) });
    workers.push(w); busy.push(false);
  }

  // ---- Session state ----
  var S = null;         // current session
  var notice = "";      // latched message about codes we can't use
  var stats = { frames: 0, decoded: 0, decodeMs: 0, width: 0, height: 0 };

  function newSession(p) {
    return { key: sessionKey(p), L: p.L, T: p.T, flags: p.flags, dec: new QBeam3.Decoder(p.L, p.T),
             started: performance.now(), lastNew: performance.now(), codes: 0, done: false, finishing: false,
             recent: [] };
  }

  // Senders number their codes consecutively, so the share of numbers seen in the last few seconds is the share of
  // codes this camera is catching. Below half, the transfer is far slower than it should be: say what to change.
  var HINT_WINDOW_MS = 5000;
  function catchRate(s, now) {
    while (s.recent.length && now - s.recent[0].t > HINT_WINDOW_MS) s.recent.shift();
    if (s.recent.length < 20) return null;
    var lo = Infinity, hi = -1;
    s.recent.forEach(function (r) { if (r.esi < lo) lo = r.esi; if (r.esi > hi) hi = r.esi; });
    return hi - lo + 1 >= 30 ? s.recent.length / (hi - lo + 1) : null;
  }
  function setHint(t) { var h = $("hint"); h.textContent = t || ""; h.style.display = t ? "block" : "none"; }
  function sessionKey(p) { return p.session + "|" + p.L + "|" + p.T + "|" + (p.flags & 0x0f); }

  function onCode(bytes) {
    var b = new Uint8Array(bytes);
    if (b.length >= 3 && b[0] === 0x51 && (b[1] === 0x31 || b[1] === 0x32)) { // "Q1" / "Q2" text frames
      notice = "Trang gửi này được tạo bởi phiên bản qbeam cũ. Hãy tạo lại bằng phiên bản mới nhất.";
      return;
    }
    var p = QBeam3.parseCode(b);
    if (!p) return;
    if (p.error === "version") { notice = "Bên gửi dùng giao thức qbeam v" + p.version + "; trình nhận này chỉ hiểu v3. Hãy cập nhật bên cũ hơn."; return; }
    if (p.error === "flags") { notice = "Bên gửi dùng tính năng mà trình nhận này không hỗ trợ. Hãy cập nhật trình nhận."; return; }
    if (p.error === "limits") { notice = "Bên gửi đang gửi tệp lớn hơn mức trình nhận này chấp nhận (256 MB)."; return; }
    if (p.error) return; // crc / length: misread, just drop it

    var now = performance.now();
    if (!S || S.key !== sessionKey(p)) {
      var idle = !S || S.done || S.dec.rank === 0 || now - S.lastNew > STALE_MS;
      if (!idle) return;
      S = newSession(p);
      notice = "";
      setError("");
    }
    if (S.done) return;
    S.codes++;
    if (!S.dec.seen.has(p.esi)) S.recent.push({ t: now, esi: p.esi }); // for the catch-rate hint
    if (S.dec.add(p.esi, p.symbol)) {
      S.lastNew = now;
      if (S.dec.complete() && !S.finishing) { S.finishing = true; finish(S); }
    }
  }

  // ---- Finishing: decrypt, parse, decompress, verify, save ----
  function finish(s) {
    var payload = s.dec.payload();
    s.receivedMs = performance.now() - s.started;
    if (s.flags & QBeam3.FLAG_ENCRYPTED) {
      setStatus("Đã nhận tệp được mã hóa. Nhập cụm mật khẩu hiển thị trên cửa sổ dòng lệnh của máy gửi.");
      $("passWrap").style.display = "block";
      $("passInput").focus();
      $("passBtn").onclick = function () {
        var pass = $("passInput").value;
        setStatus("Đang giải mã…");
        QBeam3.openEnvelope(payload, pass).then(function (container) {
          $("passWrap").style.display = "none";
          return save(s, container);
        }, function () {
          setStatus("Sai cụm mật khẩu (hoặc dữ liệu truyền bị hỏng). Hãy thử lại.");
        }).catch(function (e) { setError("Không thể lưu: " + e.message); });
      };
      return;
    }
    save(s, payload).catch(function (e) { setError("Không thể lưu: " + e.message); });
  }

  function safeName(nameBytes) {
    var name = new TextDecoder().decode(nameBytes);
    name = name.split(/[\\/]/).pop().replace(/[\u0000-\u001f\u007f]/g, "").trim();
    return !name || name === "." || name === ".." ? "qrdrop-file" : name;
  }

  // Decompressed files above this are refused: a tiny crafted gzip could otherwise expand until the phone runs out
  // of memory. Real transfers this large would take over an hour at qbeam speeds anyway.
  var MAX_SAVED_BYTES = 1024 * 1024 * 1024;

  function gunzipCapped(data) {
    var reader = new Blob([data]).stream().pipeThrough(new DecompressionStream("gzip")).getReader();
    var chunks = [], total = 0;
    function pump() {
      return reader.read().then(function (r) {
        if (r.done) {
          var out = new Uint8Array(total), pos = 0;
          chunks.forEach(function (ch) { out.set(ch, pos); pos += ch.length; });
          return out;
        }
        total += r.value.length;
        if (total > MAX_SAVED_BYTES) {
          reader.cancel();
          throw new Error("tệp sau khi giải nén vượt quá " + kb(MAX_SAVED_BYTES) + "; từ chối giải nén");
        }
        chunks.push(r.value);
        return pump();
      });
    }
    return pump();
  }

  function save(s, container) {
    var c;
    try { c = QBeam3.parseContainer(container); } catch (e) { setError("Dữ liệu truyền không đọc được: " + e.message); return Promise.resolve(); }
    var name = safeName(c.filenameUtf8);
    setStatus("Đang xác minh " + name + "…");
    var bytes = c.encoding === "gzip" ? gunzipCapped(c.data) : Promise.resolve(c.data);
    return bytes.then(function (data) {
      return crypto.subtle.digest("SHA-256", data).then(function (digest) {
        if (hex(digest) !== hex(c.sha256)) {
          setError("Sai tổng kiểm tra: có mã bị đọc nhầm. Bắt đầu lại; hãy giữ camera hướng vào bên gửi.");
          if (S === s) S = null;
          return;
        }
        s.done = true;
        window.qbeamReceiver.last = { name: name, bytes: new Uint8Array(data), ms: s.receivedMs };
        var url = URL.createObjectURL(new Blob([data]));
        var a = document.createElement("a");
        a.href = url; a.download = name;
        document.body.appendChild(a); a.click(); a.remove();
        setTimeout(function () { URL.revokeObjectURL(url); }, 30000);
        bar.style.width = "100%"; bar.textContent = "100%";
        var took = s.receivedMs >= 500 ? " trong " + (s.receivedMs / 1000).toFixed(1) + " giây, " + kb(s.L / (s.receivedMs / 1000)) + "/s" : "";
        setStatus("Đã lưu " + name + " (" + kb(data.byteLength) + ")" + took + ". Hướng camera vào bên gửi khác để nhận tệp tiếp theo.");
      });
    });
  }

  // ---- Camera and frame loop ----
  var track = null, gen = 0;

  function onWorkerMessage(wi, e) {
    var m = e.data;
    if (m.type === "fatal") { setError("Bộ giải mã không khởi động được: " + m.error); return; }
    if (m.type !== "result") return;
    busy[wi] = false;
    if (m.error) {
      if (m.copyFailed && path !== "canvas") path = path === "yplane" ? "videoframe" : "canvas";
      return;
    }
    stats.decoded++; stats.decodeMs += m.copyMs + m.decodeMs; stats.width = m.width; stats.height = m.height;
    m.codes.forEach(onCode);
  }

  function onFrame(myGen) {
    if (myGen !== gen) return; // a newer camera stream replaced this loop
    stats.frames++;
    var wi = busy.indexOf(false);
    if (wi >= 0 && video.videoWidth) {
      busy[wi] = true;
      var tryHarder = true;
      if (path !== "canvas") {
        try {
          var vf = new VideoFrame(video);
          workers[wi].postMessage({ frame: vf, path: path, tryHarder: tryHarder }, [vf]);
        } catch (err) { busy[wi] = false; path = "canvas"; }
      } else {
        createImageBitmap(video).then(function (bm) {
          workers[wi].postMessage({ bitmap: bm, tryHarder: tryHarder }, [bm]);
        }, function () { busy[wi] = false; });
      }
    }
    schedule(myGen);
  }

  var lastTime = -1;
  function schedule(myGen) {
    if (video.requestVideoFrameCallback) video.requestVideoFrameCallback(function () { onFrame(myGen); });
    else requestAnimationFrame(function () {
      if (video.currentTime !== lastTime) { lastTime = video.currentTime; onFrame(myGen); } else schedule(myGen);
    });
  }

  function startCamera(deviceId) {
    setError("");
    if (!window.isSecureContext) { setError("Truy cập camera cần trang bảo mật: hãy mở trực tiếp tệp này (file://) hoặc qua https://."); return; }
    if (track) track.stop();
    var base = deviceId ? { deviceId: { exact: deviceId } } : { facingMode: { ideal: "environment" } };
    // Ask firmly first: some browsers treat "ideal" as a hint and hand out 640x480 at 30 fps.
    var attempts = [
      { width: { min: 1920 }, height: { min: 1080 }, frameRate: { min: 60 } },
      { width: { min: 1920 }, height: { min: 1080 }, frameRate: { ideal: 60 } },
      { width: { min: 1280 }, height: { min: 720 }, frameRate: { ideal: 60 } },
      { width: { ideal: 1920 }, height: { ideal: 1080 }, frameRate: { ideal: 60 } },
    ];
    var tryNext = function (k) {
      if (k >= attempts.length) return Promise.reject(new Error("không có camera phù hợp"));
      return navigator.mediaDevices.getUserMedia({ audio: false, video: Object.assign({}, base, attempts[k]) })
        .catch(function () { return tryNext(k + 1); });
    };
    tryNext(0).then(attach).then(function () {
      $("startBtn").textContent = "Khởi động lại camera";
      listCameras();
      if (!S) setStatus("Hướng camera vào bên gửi. Cho các mã QR chiếm đầy khung hình và giữ yên.");
    }).catch(function (e) {
      setError("Camera gặp lỗi: " + e.message);
    });
  }

  function attach(stream) {
    track = stream.getVideoTracks()[0];
    try { track.applyConstraints({ advanced: [{ focusMode: "continuous" }] }).catch(function () {}); } catch (e) { /* unsupported */ }
    video.srcObject = stream;
    return video.play().then(function () { gen++; schedule(gen); });
  }

  // Test hook (web/test/e2e.html): decode any MediaStream, such as a sender canvas's captureStream(), and expose
  // the last saved file. Not used in normal operation.
  window.qbeamReceiver = { useStream: attach, last: null };

  function listCameras() {
    navigator.mediaDevices.enumerateDevices().then(function (devs) {
      var sel = $("cameraSel"), current = track && track.getSettings().deviceId;
      var cams = devs.filter(function (d) { return d.kind === "videoinput"; });
      sel.innerHTML = "";
      cams.forEach(function (d, i) {
        var o = document.createElement("option");
        o.value = d.deviceId; o.textContent = d.label || "Camera " + (i + 1);
        if (d.deviceId === current) o.selected = true;
        sel.appendChild(o);
      });
      $("cameraWrap").style.display = cams.length > 1 ? "inline-flex" : "none";
    });
  }

  $("startBtn").addEventListener("click", function () { startCamera(); });
  $("cameraSel").addEventListener("change", function (e) { startCamera(e.target.value); });
  $("resetBtn").addEventListener("click", function () { S = null; notice = ""; setError(""); bar.style.width = "0"; bar.textContent = ""; setStatus("Sẵn sàng nhận tệp mới."); });
  $("passInput").addEventListener("keydown", function (e) { if (e.key === "Enter") $("passBtn").click(); });

  // ---- Progress display ----
  var t0 = performance.now();
  setInterval(function () {
    var secs = (performance.now() - t0) / 1000;
    var set = track ? track.getSettings() : {};
    var coarse = stats.width && Math.max(stats.width, stats.height) < 1280;
    $("stats").textContent = track
      ? (stats.width ? stats.width + "×" + stats.height : "camera") + " @ " + Math.round(set.frameRate || 0) + " fps · " +
        (stats.frames / secs).toFixed(0) + " khung hình/giây · " + (stats.decoded / secs).toFixed(0) + " đã giải mã · " +
        (stats.decoded ? (stats.decodeMs / stats.decoded).toFixed(0) : "–") + " ms/mã · " + NW + " luồng · " + path
      : "";
    stats.frames = stats.decoded = stats.decodeMs = 0; t0 = performance.now();

    if (notice && (!S || S.dec.rank === 0)) setError(notice);
    else if (coarse) setError("Camera chỉ đạt " + stats.width + "×" + stats.height + ". Hãy dùng Chrome hoặc Safari; Firefox trên Android bị giới hạn ở 640×480.");
    if (!S || S.done || S.finishing) { setHint(""); return; }
    var caught = catchRate(S, performance.now());
    setHint(caught !== null && caught < 0.5
      ? "Chỉ bắt được " + Math.round(caught * 100) + "% các mã. Hãy lại gần để mã chiếm đầy khung hình, giữ yên " +
        "và tránh lóa màn hình. Nếu vẫn thấp, hãy chuyển bên gửi sang tốc độ “safe”."
      : "");
    var rank = S.dec.rank, K = S.dec.lay.K, pct = Math.floor(100 * rank / K);
    var el = (performance.now() - S.started) / 1000, rate = S.L * rank / K / Math.max(el, 0.1);
    bar.style.width = pct + "%"; bar.textContent = pct + "%";
    setStatus("Đang nhận " + kb(S.L) + (S.flags & QBeam3.FLAG_ENCRYPTED ? " (đã mã hóa)" : "") + ": " + pct + "% · " +
      kb(rate) + "/s" + (rate > 0 && rank < K ? " · còn khoảng " + Math.ceil((S.L - S.L * rank / K) / rate) + " giây" : ""));
  }, 500);

  setStatus("Nhấn “Bật camera”, sau đó hướng camera vào bên gửi.");

  // Hosted: the service worker keeps this page cached so it opens with no network. Skipped for the
  // file:// copy, which is already offline.
  if ("serviceWorker" in navigator && location.protocol === "https:") {
    navigator.serviceWorker.register("sw.js").catch(function () { /* still works without it while online */ });
  }
})();
