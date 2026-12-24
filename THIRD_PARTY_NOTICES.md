# Third-party notices

QRDrop is built on and bundles the following third-party components.

| Component | Used in | License | Source |
| --- | --- | --- | --- |
| qbeam (protocol v3, JavaScript codec, receiver page, decode worker, Android receiver) — Copyright qbeam contributors | `receiver/`, `android/`, `dist/qrdrop-receiver.html`, `dist/qrdrop-receiver.apk`, protocol work in `crates/qrdrop-core` | Apache-2.0 (`LICENSE-qbeam`, copies at `receiver/LICENSE` and `android/LICENSE`) | https://github.com/qbeam/qbeam |
| zxing-wasm 3.1.4 — Copyright (c) 2023 Ze-Zheng Wu | `receiver/vendor/zxing-reader.js`, `receiver/vendor/zxing_reader.wasm`, inlined in `dist/qrdrop-receiver.html` | MIT (`receiver/vendor/zxing-wasm.LICENSE`) | https://github.com/Sec-ant/zxing-wasm |
| zxing-cpp | compiled into `zxing_reader.wasm` and linked into the Android APK via `io.github.zxing-cpp:android:3.1.1` | Apache-2.0 | https://github.com/zxing-cpp/zxing-cpp |
| QR Code Generator for JavaScript — Copyright (c) 2009 Kazuhiko Arase | `qrcodegen.js` (used by the qbeam sender pages; not required by the receiver) | MIT (license header in file) | https://github.com/kazuhikoarase/qrcode-generator |
| qrcodegen (Rust) — Copyright (c) 2021 Project Nayuki | `crates/qrdrop-sender` QR encoding | MIT | https://github.com/nayuki/QR-Code-generator |
| Be Vietnam Pro — Copyright 2021 The Be Vietnam Pro Project Authors | bundled UI font in `crates/qrdrop-sender/assets/` | SIL Open Font License 1.1 (`crates/qrdrop-sender/assets/OFL-BeVietnamPro.txt`) | https://github.com/bettergui/BeVietnamPro |
| eframe / egui — Copyright egui contributors | desktop sender GUI | MIT OR Apache-2.0 | https://github.com/emilk/egui |
| rfd, flate2, sha2, crc32fast, thiserror, getrandom | Rust dependencies | MIT / Apache-2.0 (see crate metadata in `Cargo.lock`) | https://crates.io |

"QR Code" is a registered trademark of DENSO WAVE INCORPORATED.

The qbeam Apache-2.0 license text is in `LICENSE-qbeam`; the qbeam license headers/MIT notice for zxing-wasm are
preserved alongside the receiver sources in `receiver/` and `android/`. QRDrop's own Rust code is MIT (`LICENSE`).
