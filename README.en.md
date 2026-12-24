# QRDrop — Offline file transfer over QR code streams

[Tiếng Việt](README.md) | **English**

**Version:** [v0.2.0](https://github.com/lavie3k/qrdrop/releases/tag/v0.2.0) · **Release notes:** [RELEASE.md](RELEASE.md)

Pick a file on your computer → the app streams an animated grid of QR codes → point a phone camera at the screen → the phone reconstructs the **exact file, with its original filename**; no Internet, Wi-Fi, Bluetooth or cable required. Built by **secviva.com**.

- **Sender**: native Windows desktop app written in Rust + egui (`crates/qrdrop-sender`), shipped as `dist/QRDrop.exe`.
- **Android receiver**: `dist/qrdrop-receiver.apk` (CameraX + zxing-cpp, **no `INTERNET` permission**), based on the native qbeam v0.2.1 receiver (Apache-2.0), localized to Vietnamese, saves to `Downloads/QRDrop`, and ships with a new **QRDrop launcher icon**.
- **HTML receiver**: `dist/qrdrop-receiver.html` — a single offline HTML file embedding zxing-wasm and the qbeam v3 codec, with a centered `secviva.com` footer pill and phone safe-area padding.
- **Self-hosted web receiver (new)**: the app serves the receiver page on a loopback server, exposes it over a free **Cloudflare Quick Tunnel** HTTPS URL (no account needed), and shows a **QR code for that HTTPS URL** so a phone can open the receiver without installing the APK. File data **never goes through Cloudflare**; it still travels only via the QR screen → camera stream.
- **Protocol**: compatible with **qbeam protocol v3** (magic `0xB3 0x71`, segmented GF(2) fountain code, per-frame CRC-32, whole-file SHA-256, optional gzip). The Rust sender also works with the stock qbeam v0.2.1 receiver.

## Screenshots

| Home — Dark | Home — Light |
| --- | --- |
| [![Home — Dark](docs/screenshots/home-dark.png)](docs/screenshots/home-dark.png) | [![Home — Light](docs/screenshots/home-light.png)](docs/screenshots/home-light.png) |

![Preparation screen](docs/screenshots/prepare.png)

| Streaming — 100% of source data sent | Result screen |
| --- | --- |
| [![Streaming at 100%](docs/screenshots/streaming-100.png)](docs/screenshots/streaming-100.png) | [![Result screen](docs/screenshots/result.png)](docs/screenshots/result.png) |

| Web receiver — intro & Cloudflare Tunnel | Web receiver — live, showing the HTTPS URL QR |
| --- | --- |
| [![Web receiver — intro](docs/screenshots/host-web-start.png)](docs/screenshots/host-web-start.png) | [![Web receiver — live](docs/screenshots/host-web.png)](docs/screenshots/host-web.png) |

<p align="center">
  <img src="docs/screenshots/html-receiver-mobile.png" alt="Offline HTML receiver on a 390px mobile viewport" width="320">
</p>

## How it works

1. **Home**: choose **Choose file…** (or drag and drop a file, or run `QRDrop.exe <path-to-file>`). From here you can also:
   - **Theme**: `Light` / `Dark` (Dark by default).
   - **Language**: `Tiếng Việt` / `English` (Vietnamese by default). The whole sender UI and window title switch immediately.
   - **Save receiver page…** / **Open receiver page** to use the HTML receiver.
   - The **`secviva.com`** credit (accent color, shown on Home, Preparation and Result screens; unchanged in both languages).
2. **Preparation screen** (auto-maximizes):
   - **5-second countdown** before streaming starts by default, so you have time to aim the camera; adjustable **0–30 s** (0 = start immediately) via the `Countdown` field.
   - **QR codes per frame**: `1 code (1×1)`, `2 codes (2×1)`, `4 codes (2×2)` (default) or `6 codes (3×2)`. Fewer codes ⇒ larger modules, easier to scan, but slower.
   - **Speed**: `10–30 fps` slider (default 30).
   - Clear explanation: **“Which code should I scan? All 4!”** — every code in the grid is part of the same file; the phone scans all of them at once, so you just frame the whole grid.
   - Buttons: **Start now** (skip the countdown), **Pause / Resume** (Space), **Restart from the beginning**.
   - **< Back** (or `Esc`) is always at the top left to return to Home; the window restores to its normal size.
3. **Streaming screen**:
   - **Progress bar** directly below the top bar: `Sending 42% of source data · 1290/3067 blocks · ~12 s left · 3 px/module` (Vietnamese equivalent when in Vietnamese).
   - At **100% of source data**: the bar turns green, the status line reports `100% of source data sent · sending N repair codes · check your phone!`, and the **Finish** button appears. The app keeps streaming error-correction (repair) codes until you press **Finish** (or Pause / Back), because the phone may have missed some frames.
   - Press **Finish** → **Result screen**: filename, original → transmitted size, whether compression was used, symbols sent (source + repair), QR codes per frame, px/module, actual playback time; buttons **Back to home**, **Replay from start**, **Send more repair codes**.
   - `Space`: pause / resume. `F11`: maximize / restore. `Esc`: back to Home.
4. **On the phone**: open **QRDrop Receiver** (the APK starts the camera automatically once permission is granted) or the HTML receiver and press **Start camera**. Once enough symbols arrive, the phone verifies SHA-256, saves the file with its original name, and reports `Đã lưu …` (saved). If the camera catches too few codes, reduce the QR count (for example 4 → 2) or lower fps in the Preparation screen.
5. **Self-host the receiver as a website (Cloudflare Tunnel)** — no APK install needed:
   - From Home press **Host web receiver (Cloudflare Tunnel)**. The app serves the embedded receiver HTML on a loopback server, looks for `cloudflared` (`QRDROP_CLOUDFLARED`, beside the exe, cached at `%LOCALAPPDATA%\QRDrop\bin\cloudflared.exe`, or `PATH`), and if missing downloads the official Cloudflare release once (~55 MB, no admin rights) and runs `cloudflared tunnel --url http://127.0.0.1:<port>`.
   - Once Cloudflare issues an `https://<name>.trycloudflare.com` URL, the **Web Receiver** screen shows a **large QR code for the HTTPS URL**, plus **Copy URL / Open on this PC / Stop hosting** and **Choose file to share** buttons.
   - Scan that QR with the phone to open the HTTPS receiver page (phones require HTTPS for camera access), allow the camera, then come back and press **Choose file to share** (or pick a file from Home). Hosting keeps running in the background while you prepare and stream QR frames; it stops only when you press **Stop hosting** or close the app.
   - **File data never goes through Cloudflare or the server**: only the static receiver HTML is hosted; file bytes still travel exclusively via the QR stream from screen to camera.
   - A fresh Quick Tunnel URL can take **10–20 seconds** for DNS/HTTPS to become reachable; if the phone reports the site cannot be found, wait a few seconds and scan again. If Cloudflare Tunnel fails (offline/blocked), the app shows the error and keeps the local `http://127.0.0.1:<port>` URL for testing on this PC.

### About the completion notification and the one-way limitation

The optical channel (screen → camera) is **one-way**: the computer receives no acknowledgement from the phone. Therefore:

- The **progress bar** measures how much **source data has been displayed** (by source block count K), not how many blocks the phone has received.
- The **“100% sent”** banner and **Result screen** confirm the **sender side** has sent all source data; the result screen states this explicitly and reminds you to check the phone's `Đã lưu …` message.
- The app **cannot stop at the exact moment the phone finishes** without a feedback channel (Wi-Fi/Bluetooth/audio). That is why after 100% repair codes keep streaming until you press **Finish** or see the phone confirm the save.
- If the phone is not done when you press Finish, use **Send more repair codes** (streams extra error-correction symbols after a short countdown) or **Replay from start**.

## QR count, speed and countdown settings

All QR codes use version 30, ECC L, fixed mask 2, byte mode, 4-module quiet zone; each symbol is T = 1,710 bytes, and each frame carries an 18 B header + T-byte symbol + 4 B CRC-32. Nominal throughput (30 fps):

| QR codes / frame | Grid | Nominal KB/s | 5 MB random (20% symbol loss) | 10 MB random (20% symbol loss) |
| --- | --- | ---: | ---: | ---: |
| 1 code | 1×1 | 50.1 | 126.9 s | 258.3 s |
| 2 codes | 2×1 | 100.2 | 63.5 s | 129.2 s |
| **4 codes (default)** | 2×2 | **200.4** | **31.7 s** | **64.6 s** |
| 6 codes | 3×2 | 300.6 | 21.1 s | 43.1 s |

- 10 MB of compressible text (gzip ≈ 0.77 MB): 4 codes @30 fps ≈ **4.5 s** theoretical.
- These are **theoretical** streaming times for incompressible random files with simulated 20% symbol loss (see `tools/e2e/core-benchmark.txt`). Real-world timing depends on the phone and camera: with a good camera, 10 MB at 4 codes typically takes **1.5–3 minutes**; 6 codes are faster but require the camera to track well. Since phones only capture around 30 fps, prefer 2–4 codes or lower fps.
- The progress bar is `% = source blocks sent / K`. Example: 5 MB random ⇒ K = 3,067 blocks; at 4 codes × 30 fps, 100% of source data is reached after ~25.6 s of streaming (excluding countdown/pauses).
- On short screens, unless you changed the count yourself, the app automatically drops from 4 → 2 codes (2×1) for larger QR modules; you can change it back on the Preparation screen.

## Light/Dark theme and Vietnamese/English UI

- Two themes, **Dark** (default) and **Light**, toggled from the `Dark` / `Light` buttons on the Home top bar; cards, panels, buttons, progress bar and result screen all follow the theme. QR panels always stay white with black modules for reliable camera scanning.
- Two languages, **Tiếng Việt** (default) and **English**, selected from the dropdown next to the theme buttons; dynamic strings (progress, result, errors, file dialog) and the window title follow the current language.
- These options apply to the **desktop sender**. The Android and HTML receivers currently remain dark-themed and Vietnamese.
- Launch-time overrides (used by automated UI tests): `QRDROP_LANG=en|vi`, `QRDROP_THEME=light|dark`, `QRDROP_COUNT=1|2|4|6`, `QRDROP_FPS=10..30`, `QRDROP_COUNTDOWN=0..30`, `QRDROP_OPEN_HOST=1` (open on the Web Receiver screen), `QRDROP_AUTOHOST=1` (start hosting automatically), `QRDROP_CLOUDFLARED=<path>` (use a specific cloudflared binary).

## Window, file picker and automatic maximize/minimize

- **File picker always above the app**: `rfd::FileDialog` is parented to the QRDrop HWND (`set_parent` via `raw-window-handle`), so **Choose file** and **Save receiver page…** open as modal dialogs directly above the app window even when it is maximized or topmost — they no longer open behind it. Verified on Windows: the `#32770` dialog has `owner = HWND QRDrop`, becomes the foreground window and visibly overlays the app.
- **Automatic maximize / restore / resize**:
  - The app follows the real Windows window state (title-bar maximize/restore, dragging/resizing, minimize), not just its own buttons, so the **Maximize/Restore (F11)** label always matches reality.
  - Picking a file auto-maximizes the window. **< Back** or `Esc` restores the exact previous Home state (stays maximized if Home was maximized; restores to the normal size if Home was normal).
  - While the countdown is running (before streaming starts) and you have not manually chosen a QR count: a large/maximized window automatically uses **4 codes (2×2)**; a normal window uses **2 codes (2×1)**; a very small window uses **1 code (1×1)**. Maximizing/restoring during the countdown switches the count automatically **without resetting the countdown**. Manual choice or `QRDROP_COUNT` is always preserved.
  - The QR streaming view scales to fill the available area; other screens scroll when the window shrinks.

## Icons

- **Android**: `android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` defines an adaptive icon with `#0B151B` background and `ic_launcher_foreground.xml` drawing three finder squares plus data modules in white/teal, with a `monochrome` layer for Android 13+ themed icons. The rebuilt APK was verified to contain `color/ic_launcher_background`, `drawable/ic_launcher_foreground` and `mipmap/ic_launcher`.
- **Windows**: the window/taskbar icon is generated in `util::app_icon()` (64×64 rounded QR logo on dark background) and attached via `ViewportBuilder::with_icon` — visible next to the window title in the screenshots.

## Tests performed

```bash
cargo test -p qrdrop-core                 # 4 unit + 10 vector tests
cargo test -p qrdrop-sender --lib         # 10 tests: layouts, QR roundtrip 1/2/4/6 codes, URL QR, host, util, auto count
cargo run --release -p qrdrop-core --example e2e   # benchmark table above
cargo run -p qrdrop-sender --example export_frames -- tools/e2e/out
cd tools/e2e && npm install && cd ../.. && node tools/e2e/run.mjs   # requires Microsoft Edge
cargo run -p qrdrop-sender --example host_smoke     # requires Internet + curl (downloads cloudflared on first run)
```

Results after the latest changes:

- `qrdrop-core`: **4 + 10 tests pass** (qbeam v3 vectors, CRC, layout, fountain, reject, loss/reordering, multi-segment, 1 MB).
- `qrdrop-sender --lib`: **10 tests pass** — QR roundtrip through rqrr for **all four configurations 1/2/4/6 codes**; decoded URL QR; local HTTP server tests (`/`, `/healthz`, 404, 204 favicon, 405 POST); `*.trycloudflare.com` URL parser; QR-count-by-window-size table.
- **Real web receiver + Cloudflare Tunnel**: `host_smoke` auto-downloaded the official `cloudflared` (56,006,800 B) from Cloudflare's GitHub releases, created a Quick Tunnel HTTPS URL in ~6.7 s, and `curl` over the public URL received the exact **1,346,966-byte** receiver HTML (`QRDrop Receiver`, `qbeamReceiver`, `secviva.com` footer). The build machine's local resolver initially cached NXDOMAIN, so the smoke test used DNS-over-HTTPS on later attempts; phones on normal DNS can connect after a few seconds of propagation.
- Browser e2e: **PASS** — 20 PNG frames rendered by Rust (default **2×2, v30, T=1710**, 48 KiB, K=29) → `qrdrop-receiver.html` (zxing-wasm + JS codec) → reconstructed **49,152 bytes**, exact filename `Báo cáo cuối năm (bản thử).bin`, SHA-256 matches; **0.64 s** receive time inside a **1.51 s** total run. Image: `tools/e2e/e2e-result.png`.
- Core benchmark: 5 MB / 10 MB random files for all 1/2/4/6 code layouts plus 10 MB gzipped text; every case matches SHA-256 and filename (`tools/e2e/core-benchmark.txt`).
- Real UI (screenshots at 1920×1080 @125% scaling, DPI-aware; curated copies in `docs/screenshots/`):
  - `docs/screenshots/home-dark.png` / `home-light.png` — Vietnamese Home in Dark/Light themes with the **Host web receiver (Cloudflare Tunnel)** button and `secviva.com` credit.
  - `docs/screenshots/prepare.png` — Vietnamese Preparation screen with countdown, QR count/fps/countdown controls, and the “Which code? All 4!” explainer.
  - `docs/screenshots/streaming-100.png` — streaming 4 codes at 100%, `100% of source data sent` banner and **Finish** button.
  - `docs/screenshots/result.png` — Result screen after pressing **Finish**, with `secviva.com` below the buttons.
  - `docs/screenshots/host-web-start.png` — Web Receiver intro before hosting, showing the detected cloudflared path and **Start hosting (Cloudflare Tunnel)** button.
  - `docs/screenshots/host-web.png` — Web Receiver live: HTTPS `*.trycloudflare.com` URL QR, **Choose file to share / Copy URL / Open on this PC / Stop hosting** buttons, DNS 10–20 s hint.
  - `docs/screenshots/html-receiver-mobile.png` — HTML receiver at a 390px phone viewport, centered `secviva.com` pill.
  - **File picker**: the `#32770` dialog opens with `owner = HWND QRDrop`, becomes foreground and visibly overlays the app (`tools/e2e/dialog-test.png`).
  - **Automatic maximize/restore**: during countdown at maximized 1920×991 → **4 codes (2×2)**; restoring the window to 1250×800 → automatically switches to **2 codes (2×1)**; maximizing again → back to **4 codes (2×2)** while the countdown keeps running (`tools/e2e/prep-max.png`, `prep-restored.png`, `prep-max2.png`).
- APK: rebuilt with `./gradlew :app:assembleFossRelease` successfully (R8 + lint vital); `aapt2 dump resources` confirms the QRDrop icon; `aapt2 dump badging` shows label `QRDrop Receiver` and only `CAMERA` (+ AndroidX internal permission), with **no `INTERNET`/`ACCESS_NETWORK_STATE`**; `secviva.com` is present in `classes.dex`. Not installed on a physical phone (no device/emulator in the build environment). The Compose UI adds a centered `secviva.com` footer pill on both the camera-permission screen and the main receiver screen.

### Prebuilt artifacts (`dist/`, v0.2.0)

| File | Size | SHA-256 |
| --- | ---: | --- |
| `QRDrop.exe` (v0.2.0: web host, dialog parent, auto window, `secviva.com`) | 6,151,680 B | `dddfa6f0661abc153588457cb7fd966ea5033ebc7cf0461af26c473854589d1e` |
| `qrdrop-receiver.apk` (icon + `secviva.com` credit) | 10,394,939 B | `88511b0179d0e5dc0baa44fdeb83473c75e0cbcde9a39d5c5492d0a632e5e023` |
| `qrdrop-receiver.html` (`secviva.com` footer) | 1,346,966 B | `37a73ff355e0113b304e2603270afddef63756e2a14377b89bef9ef7929253c3` |

`dist/SHA256SUMS.txt` lists the same checksums. `QRDrop.exe` is built with `stable-x86_64-pc-windows-gnu` + w64devkit and `RUSTFLAGS="-C target-feature=+crt-static"`, so it only depends on Windows system DLLs.

## Project layout

```
qrdrop/
├─ crates/qrdrop-core/       # protocol v3: frame, container, segmented fountain, gzip, SHA-256
│  ├─ examples/e2e.rs        # 5 MB / 10 MB benchmark for 1/2/4/6 codes
│  └─ tests/                 # qbeam v3 vectors + loss/multi-segment tests
├─ crates/qrdrop-sender/     # egui/eframe GUI: Home, Preparation, QR streaming, progress, result, web host
│  ├─ src/host.rs            # local HTTP server + Cloudflare Quick Tunnel + cloudflared auto-download
│  ├─ assets/                # Be Vietnam Pro fonts, embedded qrdrop-receiver.html
│  └─ examples/              # export_frames.rs, host_smoke.rs (real tunnel check)
├─ receiver/                 # HTML receiver source (from qbeam, localized) + build.py
├─ android/                  # APK receiver source (rebranded UI, new icon) + build README
├─ docs/screenshots/         # README screenshots (shared by both languages)
├─ tools/e2e/                # Playwright/Edge harness + screenshots + benchmarks
├─ dist/                     # prebuilt artifacts + README + licenses + SHA256SUMS
├─ LICENSE (MIT)             # new QRDrop code
├─ LICENSE-qbeam             # Apache-2.0 (qbeam)
└─ THIRD_PARTY_NOTICES.md
```

## Building from source

Requires Rust ≥ 1.85; on Windows prefer MSVC (`rustup default stable-msvc`) or GNU + w64devkit.

```powershell
cargo build --release -p qrdrop-sender
# -> target\release\qrdrop-sender.exe (rename to QRDrop.exe if you like)
```

The `dist/QRDrop.exe` in this repo is built with GNU + static CRT:

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup target add x86_64-pc-windows-gnu
RUSTFLAGS="-C target-feature=+crt-static" cargo +stable-x86_64-pc-windows-gnu build --release -p qrdrop-sender
```

HTML receiver: edit files under `receiver/` and run `python receiver/build.py` from the repo root. The script writes `dist/qrdrop-receiver.html` **and** syncs `crates/qrdrop-sender/assets/qrdrop-receiver.html`; rebuild the sender afterwards because the HTML is embedded with `include_bytes!` and extracted next to the exe on first run. APK: see `android/README.md` (JDK 17 + Android SDK 36; `./gradlew :app:assembleFossRelease`).

`cloudflared` is **not bundled** (keeps the repo/exe small and avoids shipping a third-party binary): on first hosting, the app downloads the official `cloudflared-windows-amd64.exe` from Cloudflare's GitHub releases into `%LOCALAPPDATA%\QRDrop\bin\cloudflared.exe` using `curl` (PowerShell fallback on Windows), or uses the binary you point to via `QRDROP_CLOUDFLARED`, place beside `QRDrop.exe`, or put on `PATH`. To smoke-test the hosting backend without the UI: `cargo run -p qrdrop-sender --example host_smoke` (prints the public URL, fetches it with `curl` and validates the content).

## Limitations and notes

- **No encryption/authentication**: anyone who can film the screen can read the file. Do not use for sensitive data.
- **One-way**: the computer cannot know for sure whether the phone has saved the file; the progress bar and result screen describe the sender side. Press **Finish** once the phone reports `Đã lưu`, or use **Send more repair codes** if it hasn't.
- **Maximize mode** is a maximized Windows window (title bar still visible), not exclusive fullscreen: on virtual/RDP displays at 125% DPI, glow-backend exclusive/borderless fullscreen can produce a black frame or stale size; maximized always renders correctly and keeps the Windows minimize control.
- **Light/Dark and Vietnamese/English options** currently apply to the desktop sender; the Android/HTML receivers stay dark-themed and Vietnamese.
- **Changing the QR count** starts a new session (ESI resets to 0, new session ID) and restarts the countdown; changing fps or countdown does not reset the session. Press **Reset** on the phone if it is in the middle of an old session.
- Unicode filenames are preserved; the receiver strips paths, control characters and `.`/`..` names.
- There is no native iPhone/iPad app; the HTML page may be blocked from accessing the camera over `file://` by Safari/Chrome on Android — use the Android APK in that case.
- The APK is signed with the Android debug key (internal build). Public distribution requires your own release signing (`QBEAM_KEYSTORE`, see `android/README.md`).
- **Web receiver / Cloudflare Quick Tunnel** requires **Internet** to load the receiver page on the phone (file data still never crosses the network). Free, account-less Quick Tunnels have **no uptime guarantee**, a random URL that changes on every start, and are subject to Cloudflare's Terms of Service; they are a convenience/testing option — use a named tunnel or stable self-hosting for production. Some local DNS resolvers may cache NXDOMAIN for a fresh hostname for seconds to tens of seconds; if the phone cannot find the site, wait and retry (or use another network/DNS). The local server serves only static HTML (`/`, `/qrdrop-receiver.html`, `/healthz`), has no upload endpoint and never serves file data.
- **File picker**: the Windows build uses the native `rfd` dialog parented to the QRDrop HWND; in a headless environment with no window it simply returns no file. Closing the app stops the child `cloudflared` process.
- Protocol maximum is 256 MB; 5–10 MB is the primary design target.

## Hashtags & topics

[#QRCode](https://github.com/topics/qr-code) · [#AnimatedQRCode](https://github.com/topics/animated-qr-codes) · [#OfflineFileTransfer](https://github.com/topics/offline-file-transfer) · [#FileSharing](https://github.com/topics/file-sharing) · [#AirGapped](https://github.com/topics/air-gapped) · [#OpticalTransfer](https://github.com/topics/optical-transfer) · [#FountainCodes](https://github.com/topics/fountain-codes) · [#DataTransfer](https://github.com/topics/data-transfer) · [#NoInternet](https://github.com/topics/no-internet) · [#AirDropAlternative](https://github.com/topics/airdrop-alternative) · [#Rust](https://github.com/topics/rust) · [#Egui](https://github.com/topics/egui) · [#Android](https://github.com/topics/android) · [#ZXing](https://github.com/topics/zxing) · [#WASM](https://github.com/topics/wasm) · [#Windows](https://github.com/topics/windows) · [#QRDrop](https://github.com/topics/qrdrop) · [#Secviva](https://github.com/topics/secviva)

Repository topics: https://github.com/lavie3k/qrdrop/topics — `qr-code`, `qr-codes`, `animated-qr-codes`, `qr-transfer`, `offline-file-transfer`, `file-sharing`, `air-gapped`, `optical-transfer`, `fountain-codes`, `zxing`, `rust`, `egui`, `android`, `windows`, `wasm`, `airdrop-alternative`, `no-internet`, `data-transfer`, `secviva`, `qrdrop`.

## Prior art and design choices

| Project | Notes |
| --- | --- |
| [qbeam](https://github.com/qbeam/qbeam) (Apache-2.0) | **Protocol v3 + receiver foundation.** Self-contained binary frames, segmented fountain codes ≤2048 blocks/segment, zxing-wasm web receiver + Android CameraX/zxing-cpp receiver, and canonical test vectors; measured at ~250–300 KB/s. QRDrop rewrites the codec and sender in Rust, reuses the v3 spec and the localized receiver. |
| [txqr](https://github.com/divan/txqr) (Go) | Pioneered animated QR + fountain codes; reference for the idea. |
| [RaptorQR](https://github.com/infrost/RaptorQR), [AirFerry](https://github.com/UR-SillyB/AirFerry) | RaptorQ/RFC 6330 with high throughput; AirFerry has a complex Rust core and restrictive licensing, so it was only used as reference, not code. |
| [Decimen](https://github.com/tongatron/decimen-optical-transfer) | LT fountain + zxing-wasm, 2 MB limit, AGPL; reference only. |
| [QRFerry](https://github.com/deedy/qr-data-transfer) | JS + RaptorQ/WASM; reference for container framing. |
| [Cloudflare Quick Tunnel / cloudflared](https://github.com/cloudflare/cloudflared) (Apache-2.0) | Provides the free HTTPS URL for the self-hosted receiver HTML (no account required); the app downloads the official binary on demand and does **not bundle** it. |

QRDrop chose qbeam v3 because it has a bit-level specification, cross-language test vectors, a camera-optimized receiver and proven 5–10 MB transfers. All Rust components (codec, container, fountain decoder, GUI, QR renderer, progress/result flow, i18n, themes, icons) are new QRDrop code.
