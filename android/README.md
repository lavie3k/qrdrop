# QRDrop Receiver (Android)

Rebranded build of the native **qbeam v0.2.1** Android receiver (Apache-2.0, upstream: `qrbeam-research/qbeam_qbeam/android`).
It decodes **qbeam protocol v3** QR streams unchanged (CameraX + zxing-cpp + Kotlin `core` codec), saves the original
filename to **`Downloads/QRDrop`** via MediaStore, and requests **no INTERNET permission**.

- Package id kept: `dev.qbeam.app` (applicationId, namespace, Kotlin packages, `dev.qbeam.core.*` all unchanged).
- Protocol/decoder logic (`core/`, `Scanner.kt`, `Envelope.kt`, `Fountain.kt`, `Protocol.kt`, `Receiver.kt`) unchanged.
- Only rebranding + UI localization: `res/values/strings.xml` (`app_name` = `QRDrop Receiver`), visible strings in
  `MainActivity.kt` translated to Vietnamese, title `QRDrop`, save directory `Downloads/QRDrop` (`Saver.kt`).
- `LICENSE` (Apache-2.0) copied from upstream at `android/LICENSE`.

## Layout

- `android/core/` — protocol v3 codec (pure Kotlin/JVM), tested against `../protocol/test-vectors/v3.json`.
- `android/app/` — receiver app; flavours `foss` (default, no Google libraries) and `play` (Play Billing).
- `py/src/qbeam/__init__.py` and `protocol/test-vectors/v3.json` are present next to `android/` because the Gradle
  build reads the version from `../py/src/qbeam/__init__.py` and `:core:test` reads `../protocol/test-vectors/v3.json`.

## Exact build steps (Windows, from scratch)

Requires JDK 17 and Android SDK platform 36 + build-tools 36.0.0.

```bash
cd /c/Users/jodo/Downloads

# 1. JDK 17 (Temurin/Adoptium)
curl -L --fail -o jdk17.zip "https://api.adoptium.net/v3/binary/latest/17/ga/windows/x64/jdk/hotspot/normal/eclipse"
mkdir -p jdk17 && unzip -q jdk17.zip -d jdk17
# -> jdk17/jdk-17.0.21.1+2

# 2. Android cmdline-tools + SDK (cmdline-tools 13114758, platform-tools, platforms;android-36, build-tools;36.0.0)
curl -L --fail -o cmdline-tools.zip "https://dl.google.com/android/repository/commandlinetools-win-13114758_latest.zip"
mkdir -p android-sdk/cmdline-tools
unzip -q cmdline-tools.zip -d android-sdk/cmdline-tools
mv android-sdk/cmdline-tools/cmdline-tools android-sdk/cmdline-tools/latest
export ANDROID_HOME="C:/Users/jodo/Downloads/android-sdk"
export JAVA_HOME="C:/Program Files/Java/jdk-24"   # any JDK 17+ can run sdkmanager
yes | ./android-sdk/cmdline-tools/latest/bin/sdkmanager.bat --sdk_root="$ANDROID_HOME" --licenses
./android-sdk/cmdline-tools/latest/bin/sdkmanager.bat --sdk_root="$ANDROID_HOME" \
    "platform-tools" "platforms;android-36" "build-tools;36.0.0"

# 3. Build the foss release APK (signed with the Android debug key unless QBEAM_KEYSTORE is set)
cd /c/Users/jodo/Downloads/qrdrop/android
export JAVA_HOME="C:/Users/jodo/Downloads/jdk17/jdk-17.0.21.1+2"
export ANDROID_HOME="C:/Users/jodo/Downloads/android-sdk"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export PATH="$JAVA_HOME/bin:$PATH"
./gradlew :app:assembleFossRelease          # succeeded here: BUILD SUCCESSFUL in 21m 52s (cold Gradle cache)

# 4. Install on a device over ADB (optional)
adb install -r app/build/outputs/apk/foss/release/app-foss-release.apk

# 5. Publish artifact
cp app/build/outputs/apk/foss/release/app-foss-release.apk ../dist/qrdrop-receiver.apk
```

Other variants: `./gradlew :app:assembleFossDebug`, or `-Pqbeam.trial=true` for the `play` flavour (`assemblePlayRelease`).
`./gradlew :core:test` runs the protocol v3 test vectors.

Notes from this build:
- Gradle wrapper downloads Gradle 8.14 on first run; first build downloads all dependencies and the SDK build-tools 35
  (required by the Android Gradle plugin for source-jar/metadata tasks). The first run took >25 min on this 8 GB machine
  (R8 minification alone ~15-20 min); reruns with warm caches are much faster. AGP 8.13.2 / Kotlin 2.3.20 /
  compileSdk 36 / CameraX 1.5.2 / Compose BOM 2025.10.01, as upstream.
- Build warnings only: manifest remove-tags for INTERNET/ACCESS_NETWORK_STATE (no other declaration present in foss),
  Kotlin deprecation warnings in untouched upstream code.

## Icon launcher

App dùng adaptive icon QRDrop (`#0B151B` nền tối, foreground là dấu QR gồm 3 ô finder + module dữ liệu trắng/ngọc lam), kèm lớp `monochrome` cho icon themed Android 13+:

- `app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml`
- `app/src/main/res/drawable/ic_launcher_foreground.xml`
- `app/src/main/res/values/colors.xml` (`ic_launcher_background = #0B151B`)

APK được build lại bằng `./gradlew :app:assembleFossRelease`; `aapt2 dump resources` xác nhận bảng tài nguyên chứa `mipmap/ic_launcher`, `drawable/ic_launcher_foreground`, `color/ic_launcher_background`. Không thêm dependency hay quyền nào.

### Footer `secviva.com`

`MainActivity.kt` thêm composable `CreditFooter()`: đường phân cách `#263434`, pill bo tròn nền `#102C2B`, chữ `secviva.com` màu `#5CE1D2` đậm 13sp, căn giữa chân trang trong `Column` cuộn. Footer xuất hiện cả ở màn hình xin quyền camera lẫn màn hình nhận chính / kết quả, nên luôn thấy thương hiệu mà không che camera hay nút bấm.

## Verification performed on `dist/qrdrop-receiver.apk`

- File size: **10,394,939 bytes**; SHA-256: **`88511b0179d0e5dc0baa44fdeb83473c75e0cbcde9a39d5c5492d0a632e5e023`** (bản có icon QRDrop + footer `secviva.com`; bản trước đó là `f29ff818…`).
- `unzip -t`: no errors (valid zip/APK).
- `aapt2 dump badging`:
  - `package: name='dev.qbeam.app' versionCode='2001' versionName='0.2.1'` targetSdk 36, minSdk 29
  - `application-label:'QRDrop Receiver'`
  - `launchable-activity: name='dev.qbeam.app.MainActivity'`
  - permissions: `android.permission.CAMERA` and `dev.qbeam.app.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` only.
- `aapt2 dump permissions`: **no `android.permission.INTERNET`** (and no `ACCESS_NETWORK_STATE`).
- `aapt2 dump resources`: `mipmap/ic_launcher`, `drawable/ic_launcher_foreground`, `color/ic_launcher_background` present (new launcher icon).
- `apksigner verify --verbose --print-certs`: Verifies (APK Signature Scheme v2); signer `C=US, O=Android, CN=Android Debug`
  (debug key, as expected when `QBEAM_KEYSTORE` is unset). Cert SHA-256 `30839c7783485a39aef07ad8f516c66c00ab40b1b8823ba8f666fd7e1234224d`.
- DEX string check: `QRDrop`, `Downloads/QRDrop`, `secviva.com` and Vietnamese UI strings (`Cho phép camera`, `qbeam.dev/r trong Chrome.`) present.
- Stock reference `dist/qbeam-receiver-v0.2.1.apk` (sha256 `4159f714...4e8308`, label `qbeam`) left untouched for comparison.

## Verification commands

```bash
BT=/c/Users/jodo/Downloads/android-sdk/build-tools/36.0.0
unzip -t /c/Users/jodo/Downloads/qrdrop/dist/qrdrop-receiver.apk | tail -2
"$BT/aapt2.exe" dump badging "C:/Users/jodo/Downloads/qrdrop/dist/qrdrop-receiver.apk" | grep -E "^package:|application-label:|uses-permission"
"$BT/aapt2.exe" dump permissions "C:/Users/jodo/Downloads/qrdrop/dist/qrdrop-receiver.apk"
JAVA_HOME="C:/Users/jodo/Downloads/jdk17/jdk-17.0.21.1+2" "$BT/apksigner.bat" verify --verbose --print-certs \
    "C:/Users/jodo/Downloads/qrdrop/dist/qrdrop-receiver.apk"
sha256sum /c/Users/jodo/Downloads/qrdrop/dist/qrdrop-receiver.apk
```
