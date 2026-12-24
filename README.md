# QRDrop — chia sẻ tệp qua chuỗi mã QR, hoàn toàn ngoại tuyến

**Tiếng Việt** · [English](README.en.md)

**Phiên bản:** [v0.2.0](https://github.com/lavie3k/qrdrop/releases/tag/v0.2.0) · **Ghi chú phát hành:** [RELEASE.md](RELEASE.md)

Chọn tệp trên máy tính → ứng dụng phát lưới mã QR động → điện thoại hướng camera vào màn hình → nhận lại **đúng tệp, đúng tên gốc**; không cần Internet, Wi-Fi, Bluetooth hay cáp. Ghi công **secviva.com**.

- **Sender**: ứng dụng desktop Windows viết bằng Rust + egui (`crates/qrdrop-sender`), đóng gói sẵn `dist/QRDrop.exe`.
- **Receiver Android**: APK `dist/qrdrop-receiver.apk` (CameraX + zxing-cpp, không có quyền `INTERNET`), dựa trên receiver native của qbeam v0.2.1 (Apache-2.0), đã Việt hóa, lưu vào `Downloads/QRDrop`, có **icon launcher QRDrop** mới.
- **Receiver HTML**: `dist/qrdrop-receiver.html` — một tệp HTML offline, nhúng zxing-wasm + codec qbeam v3; footer pill `secviva.com` căn giữa, có padding an toàn cho màn hình điện thoại.
- **Web receiver tự host (mới)**: app mở server cục bộ chỉ phục vụ trang nhận, rồi tạo **Cloudflare Quick Tunnel** HTTPS miễn phí (không cần tài khoản) và hiển thị **mã QR của URL HTTPS** để điện thoại quét mở trang nhận — không cần cài APK. Tệp **không đi qua Cloudflare**; dữ liệu vẫn truyền bằng chuỗi QR màn hình → camera.
- **Protocol**: tương thích **qbeam protocol v3** (magic `0xB3 0x71`, fountain code phân đoạn GF(2), CRC-32 mỗi khung, SHA-256 toàn tệp, gzip tùy chọn). Sender Rust dùng được với receiver qbeam v0.2.1 gốc.

## Hình ảnh minh hoạ

| Home — Tối | Home — Sáng |
| --- | --- |
| [![Home — Tối](docs/screenshots/home-dark.png)](docs/screenshots/home-dark.png) | [![Home — Sáng](docs/screenshots/home-light.png)](docs/screenshots/home-light.png) |

![Màn hình chuẩn bị](docs/screenshots/prepare.png)

| Đang phát — đủ 100% dữ liệu gốc | Màn hình kết quả |
| --- | --- |
| [![Đang phát 100%](docs/screenshots/streaming-100.png)](docs/screenshots/streaming-100.png) | [![Màn hình kết quả](docs/screenshots/result.png)](docs/screenshots/result.png) |

| Web receiver — giới thiệu & Cloudflare Tunnel | Web receiver — đang chạy, hiện QR URL HTTPS |
| --- | --- |
| [![Web receiver — giới thiệu](docs/screenshots/host-web-start.png)](docs/screenshots/host-web-start.png) | [![Web receiver — đang chạy](docs/screenshots/host-web.png)](docs/screenshots/host-web.png) |

<p align="center">
  <img src="docs/screenshots/html-receiver-mobile.png" alt="Trang nhận HTML trên khung điện thoại 390px" width="320">
</p>

## Luồng sử dụng

1. **Home**: chọn **Chọn tệp…** (hoặc kéo thả tệp, hoặc `QRDrop.exe <đường-dẫn-tệp>`). Tại đây có:
   - **Giao diện**: `Sáng` / `Tối` (mặc định Tối).
   - **Ngôn ngữ**: `Tiếng Việt` / `English` (mặc định Tiếng Việt). Toàn bộ giao diện sender đổi theo ngay; tiêu đề cửa sổ cũng đổi.
   - **Lưu trang nhận…** / **Mở trang nhận** để dùng receiver HTML.
   - Dòng ghi công **“secviva.com”** (màu nhấn, hiển thị ở Home, màn hình chuẩn bị và kết quả; giữ nguyên ở cả hai ngôn ngữ).
2. **Màn hình chuẩn bị** (tự phóng to):
   - **Đếm ngược 5 giây** mặc định trước khi phát — đủ thời gian hướng camera, không còn cảnh mã QR chạy ngay lập tức. Có thể đổi **0–30 giây** (0 = bắt đầu ngay) bằng ô `Đếm ngược`.
   - **Số mã QR mỗi khung**: `1 mã (1×1)`, `2 mã (2×1)`, `4 mã (2×2)` (mặc định) hoặc `6 mã (3×2)`. Ít mã hơn ⇒ mỗi mã to hơn, dễ quét hơn nhưng chậm hơn.
   - **Tốc độ**: thanh trượt `10–30 fps` (mặc định 30).
   - Giải thích rõ: **“Quét mã nào? Cả 4 mã!”** — tất cả mã trong lưới là các phần của cùng một tệp; điện thoại tự quét tất cả cùng lúc, người dùng không phải chọn mã nào, chỉ cần đưa cả lưới vào khung hình.
   - Nút **Bắt đầu ngay** (bỏ qua đếm ngược), **Tạm dừng / Tiếp tục** (Space), **Bắt đầu lại từ đầu**.
   - Nút **< Quay lại** (hoặc `Esc`) luôn ở góc trên để về Home; cửa sổ thu nhỏ về kích thước thường.
3. **Màn hình phát QR**:
   - **Thanh tiến trình** ngay dưới thanh trên: `Đang phát 42% dữ liệu gốc · 1290/3067 khối · còn ~12 giây · 3 px/module` (bản tiếng Anh tương ứng).
   - Khi phát đủ **100% dữ liệu gốc**: thanh chuyển xanh, dòng trạng thái báo `Đã phát xong 100% dữ liệu gốc · đang gửi N mã bù · kiểm tra điện thoại!`, nút **Kết thúc** xuất hiện. Ứng dụng vẫn tiếp tục phát mã sửa lỗi (repair) cho tới khi bạn bấm **Kết thúc** (hoặc Tạm dừng / Quay lại), vì điện thoại có thể đã lỡ một số khung.
   - Bấm **Kết thúc** → màn hình **kết quả**: tên tệp, kích thước gốc → kích thước truyền, nén hay không, số symbol đã phát (khối nguồn + mã bù), số mã QR mỗi khung, px/module, thời gian phát thực tế; các nút **Về màn hình chính**, **Phát lại từ đầu**, **Tiếp tục phát bù**.
   - `Space`: tạm dừng / tiếp tục. `F11`: phóng to / thu nhỏ. `Esc`: quay lại Home.
4. **Trên điện thoại**: mở **QRDrop Receiver** (APK tự bật camera sau khi cấp quyền) hoặc trang nhận HTML rồi bấm **Bật camera**. Khi đủ mã, điện thoại kiểm tra SHA-256, lưu đúng tên gốc và báo `Đã lưu …`. Nếu camera bắt ít mã, giảm số mã QR (ví dụ 4 → 2) hoặc giảm fps trong màn hình chuẩn bị.
5. **Tự host trang nhận qua web (Cloudflare Tunnel)** — không cần cài APK:
   - Từ Home bấm **Tự host trang nhận web (Cloudflare Tunnel)**. App mở server cục bộ chỉ phục vụ trang nhận HTML, tìm `cloudflared` (biến `QRDROP_CLOUDFLARED`, cạnh exe, cache `%LOCALAPPDATA%\QRDrop\bin\cloudflared.exe`, hoặc `PATH`) và nếu chưa có sẽ tải bản chính thức từ GitHub Cloudflare một lần (~55 MB, không cần quyền admin) rồi chạy `cloudflared tunnel --url http://127.0.0.1:<port>`.
   - Khi Cloudflare cấp URL dạng `https://<tên>.trycloudflare.com`, màn hình **Web Receiver** hiển thị **mã QR lớn của URL HTTPS**, nút **Sao chép URL / Mở trên máy tính / Dừng host** và **Chọn tệp để chia sẻ**.
   - Quét mã QR đó trên điện thoại để mở trang nhận HTTPS (camera điện thoại yêu cầu HTTPS), cấp quyền camera, rồi quay lại app bấm **Chọn tệp để chia sẻ** (hoặc về Home chọn tệp). Host vẫn chạy nền khi chuyển sang màn hình chuẩn bị/phát QR và chỉ dừng khi bấm **Dừng host** hoặc đóng app.
   - **Tệp không đi qua Cloudflare hay server**: chỉ trang HTML tĩnh được host; dữ liệu tệp vẫn chỉ truyền bằng chuỗi QR từ màn hình sang camera.
   - URL Quick Tunnel mới có thể cần **10–20 giây** để DNS/HTTPS sẵn sàng; nếu điện thoại báo không tìm thấy trang, đợi vài giây rồi quét lại. Nếu Cloudflare Tunnel lỗi (mất mạng, bị chặn), app hiển thị lỗi và vẫn giữ URL local `http://127.0.0.1:<port>` để thử trên máy tính.

### Về “thông báo kết quả” và giới hạn một chiều

Kênh quang học (màn hình → camera) là **một chiều**: máy tính không nhận được tín hiệu xác nhận từ điện thoại. Vì vậy:

- **Thanh tiến trình** đo lượng **dữ liệu gốc đã được phát** (theo số khối nguồn K), không phải số khối điện thoại đã nhận.
- Thông báo **“Đã phát xong 100%”** và màn hình **kết quả** xác nhận **phía gửi** đã phát đủ dữ liệu; màn hình kết quả ghi rõ điều này và nhắc kiểm tra thông báo `Đã lưu …` trên điện thoại.
- Ứng dụng **không thể tự dừng đúng lúc điện thoại nhận xong** nếu không có kênh phản hồi (Wi-Fi/Bluetooth/âm thanh). Vì vậy sau 100% mã bù tiếp tục được phát cho tới khi người dùng bấm **Kết thúc** hoặc thấy điện thoại báo đã lưu.
- Nếu điện thoại chưa xong khi đã bấm Kết thúc, dùng **Tiếp tục phát bù** (phát thêm mã sửa lỗi, có đếm ngược) hoặc **Phát lại từ đầu**.

## Cấu hình số mã QR, tốc độ và đếm ngược

Tất cả mã dùng QR phiên bản 30, ECC L, mask cố định 2, byte mode, quiet zone 4 module; mỗi symbol T = 1.710 byte, mỗi khung có 18 B header + T byte symbol + 4 B CRC-32. Tốc độ danh nghĩa (30 fps):

| Số mã / khung | Lưới | KB/s danh nghĩa | 5 MB ngẫu nhiên (mất 20% symbol) | 10 MB ngẫu nhiên (mất 20% symbol) |
| --- | --- | ---: | ---: | ---: |
| 1 mã | 1×1 | 50,1 | 126,9 s | 258,3 s |
| 2 mã | 2×1 | 100,2 | 63,5 s | 129,2 s |
| **4 mã (mặc định)** | 2×2 | **200,4** | **31,7 s** | **64,6 s** |
| 6 mã | 3×2 | 300,6 | 21,1 s | 43,1 s |

- 10 MB văn bản nén được (gzip còn ~0,77 MB): 4 mã @30 fps ≈ **4,5 s** lý thuyết.
- Đây là thời gian phát **lý thuyết** cho tệp ngẫu nhiên không nén được, mô phỏng mất 20% symbol (xem `tools/e2e/core-benchmark.txt`). Thực tế phụ thuộc camera/điện thoại: với camera tốt, 10 MB ở 4 mã thường mất khoảng **1,5–3 phút**; 6 mã nhanh hơn nhưng cần camera bám tốt. Trên điện thoại chỉ 30 fps nên dùng 2–4 mã hoặc giảm fps.
- Thanh tiến trình tính `% = số khối nguồn đã phát / K`. Ví dụ 5 MB ngẫu nhiên: K = 3.067 khối; ở 4 mã × 30 fps, 100% nguồn đạt sau ~25,6 giây phát (chưa tính thời gian đếm ngược/tạm dừng).
- Trên màn hình thấp, nếu người dùng chưa tự đổi số mã, ứng dụng tự giảm từ 4 → 2 mã (2×1) để mã QR to hơn; có thể đổi lại trong màn hình chuẩn bị.

## Giao diện Sáng/Tối và Tiếng Việt/English

- Hai theme **Tối** (mặc định) và **Sáng**, đổi bằng nút `Tối` / `Sáng` ở thanh trên màn hình Home; toàn bộ panel, thẻ, nút, thanh tiến trình, màn hình kết quả đổi màu theo. Khung QR luôn nền trắng/mã đen để camera quét tốt.
- Hai ngôn ngữ **Tiếng Việt** (mặc định) và **English**, đổi bằng combobox cạnh nút giao diện; chuỗi động (tiến trình, kết quả, thông báo lỗi, hộp thoại chọn tệp) đều theo ngôn ngữ hiện tại; tiêu đề cửa sổ đổi theo.
- Tùy chọn này áp dụng cho **ứng dụng gửi trên máy tính**. Receiver Android/HTML hiện giữ giao diện tối và tiếng Việt.
- Có thể đặt sẵn khi khởi chạy (dùng cho kiểm thử tự động): `QRDROP_LANG=en|vi`, `QRDROP_THEME=light|dark`, `QRDROP_COUNT=1|2|4|6`, `QRDROP_FPS=10..30`, `QRDROP_COUNTDOWN=0..30`, `QRDROP_OPEN_HOST=1` (mở sẵn màn hình Web Receiver), `QRDROP_AUTOHOST=1` (tự bắt đầu host khi khởi chạy), `QRDROP_CLOUDFLARED=<đường-dẫn>` (dùng bản cloudflared chỉ định).

## Cửa sổ, hộp thoại chọn tệp và tự động phóng to/thu nhỏ

- **Hộp thoại chọn tệp luôn nằm trên app**: `rfd::FileDialog` được gắn cửa sổ cha là HWND của QRDrop (`set_parent` với `raw-window-handle`), nên hộp thoại **Chọn tệp** và **Lưu trang nhận…** mở modal ngay trên cửa sổ app, kể cả khi app đang maximized hoặc topmost; không còn bị chìm phía sau. Đã kiểm tra thực tế: hộp thoại `#32770` có `owner = HWND QRDrop`, là foreground window và hiển thị đè lên app.
- **Tự động phóng to / thu nhỏ theo cửa sổ người dùng**:
  - App theo dõi trạng thái thật từ Windows (bấm nút maximize/restore trên thanh tiêu đề, kéo giãn hoặc thu nhỏ cửa sổ), không chỉ nút trong app; nhãn **Phóng to/Thu nhỏ (F11)** luôn khớp trạng thái thật.
  - Chọn tệp → app tự phóng to. Bấm **< Quay lại** hoặc `Esc` → app tự trở về đúng trạng thái Home trước đó (nếu Home đang maximized thì giữ maximized; nếu Home ở kích thước thường thì thu nhỏ lại).
  - Trong lúc đếm ngược (chưa bắt đầu phát) và nếu bạn chưa tự chọn số mã QR: kéo lớn/maximized → tự dùng **4 mã (2×2)**; cửa sổ thường → **2 mã (2×1)**; cửa sổ rất nhỏ → **1 mã (1×1)**. Đổi kích thước qua lại giữa lúc đếm ngược tự tăng/giảm số mã mà **không reset đếm ngược**. Đã chọn tay hoặc đặt `QRDROP_COUNT` thì giữ nguyên lựa chọn.
  - Màn hình phát QR tự co giãn lấp đầy khung; các màn hình khác tự cuộn khi cửa sổ nhỏ lại.

## Icon

- **Android**: `android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` dùng adaptive icon nền `#0B151B`, foreground `ic_launcher_foreground.xml` vẽ 3 ô finder + module dữ liệu màu trắng/ngọc lam; đã thêm `monochrome` cho icon themed Android 13+. APK đã build lại và kiểm tra bảng tài nguyên chứa `color/ic_launcher_background`, `drawable/ic_launcher_foreground`, `mipmap/ic_launcher`.
- **Windows**: icon cửa sổ/taskbar được tạo trong `util::app_icon()` (logo QR 64×64, nền tối bo góc) và gắn qua `ViewportBuilder::with_icon` — thấy trong ảnh chụp cạnh tiêu đề cửa sổ.

## Kiểm thử đã chạy

```bash
cargo test -p qrdrop-core                 # 4 unit + 10 vector tests
cargo test -p qrdrop-sender --lib         # 10 tests: layouts, QR roundtrip 1/2/4/6 mã, URL QR, host, util, auto count
cargo run --release -p qrdrop-core --example e2e   # bảng benchmark ở trên
cargo run -p qrdrop-sender --example export_frames -- tools/e2e/out
cd tools/e2e && npm install && cd ../.. && node tools/e2e/run.mjs   # cần Microsoft Edge
cargo run -p qrdrop-sender --example host_smoke     # cần Internet + curl (tự tải cloudflared lần đầu)
```

Kết quả sau thay đổi cuối cùng:

- `qrdrop-core`: **4 + 10 test pass** (vector qbeam v3, CRC, layout, fountain, reject, mất gói/đảo thứ tự, đa đoạn, 1 MB).
- `qrdrop-sender --lib`: **10 test pass** — round-trip QR qua rqrr cho **cả 4 cấu hình 1/2/4/6 mã**; QR URL Cloudflare giải được bằng rqrr; test local HTTP server (`/`, `/healthz`, 404, 204 favicon, 405 POST); parser URL `*.trycloudflare.com`; bảng chọn số mã theo kích thước cửa sổ.
- **Web receiver + Cloudflare Tunnel thật**: `host_smoke` tự tải `cloudflared` chính thức (56.006.800 B) từ GitHub Cloudflare, tạo Quick Tunnel HTTPS trong ~6,7 giây, và `curl` qua URL công khai nhận đúng **1.346.966 byte** trang nhận HTML (`QRDrop Receiver`, `qbeamReceiver`, footer `secviva.com`). DNS nội bộ trong môi trường build cache NXDOMAIN ban đầu nên smoke test dùng DNS-over-HTTPS cho lượt sau; điện thoại có DNS bình thường sẽ truy cập được sau vài giây lan truyền.
- Browser e2e: **PASS** — 20 khung PNG do Rust render (mặc định **2×2, v30, T=1710**, 48 KiB, K=29) → `qrdrop-receiver.html` (zxing-wasm + codec JS) → nhận đúng **49.152 byte**, đúng tên `Báo cáo cuối năm (bản thử).bin`, SHA-256 khớp; **0,64 giây** (thời gian nhận) trong **1,51 giây** tổng thử nghiệm. Ảnh: `tools/e2e/e2e-result.png`.
- Core benchmark: 5 MB / 10 MB ngẫu nhiên cho cả 1/2/4/6 mã + 10 MB văn bản gzip; mọi trường hợp SHA-256 và tên tệp khớp (`tools/e2e/core-benchmark.txt`).
- Giao diện thật (chụp màn hình 1920×1080 @125%, DPI-aware; bản sao trong `docs/screenshots/` được nhúng trong mục Hình ảnh minh hoạ):
  - `docs/screenshots/home-dark.png` / `home-light.png` — Home tiếng Việt theme Tối/Sáng, có nút **Tự host trang nhận web (Cloudflare Tunnel)** và ghi công `secviva.com`.
  - `docs/screenshots/prepare.png` — màn hình chuẩn bị tiếng Việt, đếm ngược, tùy chỉnh số mã/fps/đếm ngược, giải thích “Quét mã nào? Cả 4 mã!”.
  - `docs/screenshots/streaming-100.png` — đang phát 4 mã ở 100%, banner `Đã phát xong 100% dữ liệu gốc` và nút **Kết thúc**.
  - `docs/screenshots/result.png` — màn hình kết quả sau khi bấm **Kết thúc**, có dòng `secviva.com`.
  - `docs/screenshots/host-web-start.png` — màn hình Web Receiver lúc chưa host, hiển thị cloudflared đã tìm thấy và nút **Bắt đầu host (Cloudflare Tunnel)**.
  - `docs/screenshots/host-web.png` — Web Receiver đang chạy: QR URL HTTPS `*.trycloudflare.com`, nút **Chọn tệp để chia sẻ / Sao chép URL / Mở trên máy tính / Dừng host**, ghi chú DNS 10–20 giây.
  - `docs/screenshots/html-receiver-mobile.png` — trang nhận HTML ở khung điện thoại 390px, pill `secviva.com`.
  - **Hộp thoại chọn tệp**: hộp thoại `#32770` mở với `owner = HWND QRDrop`, là foreground window và chụp ảnh cho thấy nằm đè lên app (`tools/e2e/dialog-test.png`).
  - **Tự động phóng to/thu nhỏ**: đang đếm ngược ở cửa sổ maximized 1920×991 → **4 mã (2×2)**; người dùng restore về 1250×800 → tự chuyển **2 mã (2×1)**; maximize lại → tự về **4 mã (2×2)**, đồng hồ đếm ngược tiếp tục không reset (`tools/e2e/prep-max.png`, `prep-restored.png`, `prep-max2.png`).
- APK: build lại `./gradlew :app:assembleFossRelease` thành công (R8 + lint vital); `aapt2 dump resources` xác nhận icon QRDrop; `aapt2 dump badging` label `QRDrop Receiver`, chỉ quyền `CAMERA` (+ quyền nội bộ AndroidX), **không có `INTERNET`/`ACCESS_NETWORK_STATE`**; chuỗi `secviva.com` có trong `classes.dex`; chưa cài trên điện thoại thật (không có thiết bị/emulator trong môi trường build). Giao diện Compose thêm pill `secviva.com` căn giữa ở chân trang (cả màn hình xin quyền camera lẫn màn hình nhận chính).

### Bản dựng sẵn (`dist/`, v0.2.0)

| Tệp | Kích thước | SHA-256 |
| --- | ---: | --- |
| `QRDrop.exe` (v0.2.0: web host, dialog parent, auto window, `secviva.com`) | 6.151.680 B | `dddfa6f0661abc153588457cb7fd966ea5033ebc7cf0461af26c473854589d1e` |
| `qrdrop-receiver.apk` (icon + credit `secviva.com`) | 10.394.939 B | `88511b0179d0e5dc0baa44fdeb83473c75e0cbcde9a39d5c5492d0a632e5e023` |
| `qrdrop-receiver.html` (footer `secviva.com`) | 1.346.966 B | `37a73ff355e0113b304e2603270afddef63756e2a14377b89bef9ef7929253c3` |

`dist/SHA256SUMS.txt` chứa cùng các mã trên. `QRDrop.exe` build bằng `stable-x86_64-pc-windows-gnu` + w64devkit, `RUSTFLAGS="-C target-feature=+crt-static"` nên chỉ phụ thuộc DLL hệ thống Windows.

## Cấu trúc

```
qrdrop/
├─ crates/qrdrop-core/       # protocol v3: frame, container, fountain segmented, gzip, SHA-256
│  ├─ examples/e2e.rs        # benchmark 5 MB / 10 MB cho 1/2/4/6 mã
│  └─ tests/                 # vector qbeam v3 + test mất gói/đa đoạn
├─ crates/qrdrop-sender/     # GUI egui/eframe: Home, chuẩn bị, phát QR, tiến trình, kết quả, web host
│  ├─ src/host.rs            # local HTTP server + Cloudflare Quick Tunnel + auto-download cloudflared
│  ├─ assets/                # font Be Vietnam Pro, qrdrop-receiver.html nhúng
│  └─ examples/              # export_frames.rs, host_smoke.rs (kiểm tra tunnel thật)
├─ receiver/                 # nguồn trang nhận HTML (từ qbeam, Việt hóa) + build.py
├─ android/                  # nguồn APK receiver (đổi tên/UI, icon mới) + README build
├─ docs/screenshots/         # ảnh minh hoạ dùng chung cho README Việt/English
├─ tools/e2e/                # harness Playwright/Edge + ảnh chụp + benchmark
├─ dist/                     # bản dựng sẵn + README + giấy phép + SHA256SUMS
├─ LICENSE (MIT)             # mã QRDrop viết mới
├─ LICENSE-qbeam             # Apache-2.0 (qbeam)
└─ THIRD_PARTY_NOTICES.md
```

## Tự build

Yêu cầu Rust ≥ 1.85; trên Windows nên dùng MSVC (`rustup default stable-msvc`) hoặc GNU + w64devkit.

```powershell
cargo build --release -p qrdrop-sender
# -> target\release\qrdrop-sender.exe (đổi tên thành QRDrop.exe nếu muốn)
```

Bản `dist/QRDrop.exe` trong gói build bằng GNU + static CRT:

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup target add x86_64-pc-windows-gnu
RUSTFLAGS="-C target-feature=+crt-static" cargo +stable-x86_64-pc-windows-gnu build --release -p qrdrop-sender
```

Trang nhận HTML: sửa trong `receiver/` rồi chạy `python receiver/build.py` (từ thư mục gốc). Script ghi ra `dist/qrdrop-receiver.html` **và** đồng bộ `crates/qrdrop-sender/assets/qrdrop-receiver.html`; sau đó build lại sender vì HTML được nhúng bằng `include_bytes!` vào exe và tự trích ra cạnh exe lần đầu chạy. APK: xem `android/README.md` (JDK 17 + Android SDK 36; `./gradlew :app:assembleFossRelease`).

Cloudflared **không được đóng gói kèm** (để repo/exe gọn và không kèm binary bên thứ ba): khi bấm host lần đầu, app tải bản chính thức `cloudflared-windows-amd64.exe` từ GitHub Cloudflare vào `%LOCALAPPDATA%\QRDrop\bin\cloudflared.exe` bằng `curl` (có fallback PowerShell trên Windows), hoặc dùng bản bạn chỉ định qua `QRDROP_CLOUDFLARED`, đặt cạnh `QRDrop.exe`, hoặc trong `PATH`. Muốn kiểm tra nhanh backend hosting mà không mở UI: `cargo run -p qrdrop-sender --example host_smoke` (in URL công khai, tải trang qua `curl` và kiểm tra nội dung).

## Giới hạn và lưu ý

- **Không mã hóa/xác thực**: ai quay được màn hình đều đọc được tệp. Không dùng cho dữ liệu nhạy cảm.
- **Một chiều**: máy tính không biết chính xác điện thoại đã lưu hay chưa; thanh tiến trình/kết quả là phía gửi. Bấm **Kết thúc** khi điện thoại đã báo `Đã lưu`, hoặc dùng **Tiếp tục phát bù** nếu chưa.
- **Chế độ phóng to** là cửa sổ Windows maximized (vẫn còn thanh tiêu đề), không phải exclusive fullscreen: trên màn hình ảo/RDP 125% DPI, exclusive/borderless fullscreen của backend glow cho khung hình đen hoặc kích thước cũ; maximized luôn vẽ đúng và giữ nút thu nhỏ của Windows.
- **Giao diện Sáng/Tối và Tiếng Việt/English** hiện áp dụng cho sender trên máy tính; receiver Android/HTML giữ giao diện tối/tiếng Việt.
- **Đổi số mã QR** tạo phiên mới (ESI về 0, session mới) và bắt đầu lại đếm ngược; đổi fps hoặc đếm ngược không đổi phiên. Trên điện thoại bấm **Đặt lại** nếu đang nhận dở phiên cũ.
- Tệp tên Unicode được giữ nguyên; receiver loại bỏ đường dẫn, ký tự điều khiển và tên `.`/`..`.
- iPhone/iPad chưa có app native; trang HTML có thể bị Safari/Chrome Android chặn camera từ `file://` — khi đó dùng APK Android.
- APK ký bằng khóa debug Android (bản nội bộ). Muốn phát hành cần ký release riêng (`QBEAM_KEYSTORE`, xem `android/README.md`).
- **Web receiver / Cloudflare Quick Tunnel** cần **Internet** để mở trang nhận trên điện thoại (dữ liệu tệp vẫn không đi qua mạng). Quick Tunnel miễn phí không có tài khoản, **không đảm bảo uptime**, URL ngẫu nhiên thay đổi mỗi lần host và chịu Điều khoản dịch vụ Cloudflare; dùng cho tiện lợi/thử nghiệm, production nên dùng named tunnel hoặc tự host ổn định. Một số DNS nội bộ có thể cache NXDOMAIN cho hostname mới vài giây–vài chục giây; nếu điện thoại báo không tìm thấy trang hãy đợi và thử lại (hoặc dùng DNS/mạng khác). Server cục bộ chỉ phục vụ trang HTML tĩnh (`/`, `/qrdrop-receiver.html`, `/healthz`), không có endpoint upload và không phục vụ dữ liệu tệp.
- **Hộp thoại chọn tệp**: bản Windows dùng hộp thoại native qua `rfd`, gắn owner HWND của app; nếu chạy dưới môi trường không có cửa sổ (test headless) thì trả về không có tệp. Khi đóng app, tiến trình `cloudflared` con được dừng cùng.
- Kích thước tối đa theo protocol 256 MB; 5–10 MB là vùng thiết kế chính.

## Hashtag & topics

[#QRCode](https://github.com/topics/qr-code) · [#AnimatedQRCode](https://github.com/topics/animated-qr-codes) · [#OfflineFileTransfer](https://github.com/topics/offline-file-transfer) · [#FileSharing](https://github.com/topics/file-sharing) · [#AirGapped](https://github.com/topics/air-gapped) · [#OpticalTransfer](https://github.com/topics/optical-transfer) · [#FountainCodes](https://github.com/topics/fountain-codes) · [#DataTransfer](https://github.com/topics/data-transfer) · [#NoInternet](https://github.com/topics/no-internet) · [#AirDropAlternative](https://github.com/topics/airdrop-alternative) · [#Rust](https://github.com/topics/rust) · [#Egui](https://github.com/topics/egui) · [#Android](https://github.com/topics/android) · [#ZXing](https://github.com/topics/zxing) · [#WASM](https://github.com/topics/wasm) · [#Windows](https://github.com/topics/windows) · [#QRDrop](https://github.com/topics/qrdrop) · [#Secviva](https://github.com/topics/secviva)

Repository topics: https://github.com/lavie3k/qrdrop/topics — gồm `qr-code`, `qr-codes`, `animated-qr-codes`, `qr-transfer`, `offline-file-transfer`, `file-sharing`, `air-gapped`, `optical-transfer`, `fountain-codes`, `zxing`, `rust`, `egui`, `android`, `windows`, `wasm`, `airdrop-alternative`, `no-internet`, `data-transfer`, `secviva`, `qrdrop`.

## Nghiên cứu dự án có sẵn và lựa chọn thiết kế

| Dự án | Nhận xét |
| --- | --- |
| [qbeam](https://github.com/qbeam/qbeam) (Apache-2.0) | **Nền tảng protocol v3 + receiver.** Khung nhị phân tự chứa, fountain phân đoạn ≤2048 khối/đoạn, có receiver web zxing-wasm + Android CameraX/zxing-cpp và test vector chuẩn; đo thực tế ~250–300 KB/s. QRDrop viết lại codec + sender bằng Rust, tái dùng spec v3 và receiver đã Việt hóa. |
| [txqr](https://github.com/divan/txqr) (Go) | Tiên phong animated QR + fountain; tham khảo ý tưởng. |
| [RaptorQR](https://github.com/infrost/RaptorQR), [AirFerry](https://github.com/UR-SillyB/AirFerry) | RaptorQ/RFC 6330, throughput cao; AirFerry có core Rust phức tạp và license hạn chế nên chỉ tham khảo, không dùng mã. |
| [Decimen](https://github.com/tongatron/decimen-optical-transfer) | Fountain LT + zxing-wasm, giới hạn 2 MB, AGPL; tham khảo. |
| [QRFerry](https://github.com/deedy/qr-data-transfer) | JS + RaptorQ/WASM; tham khảo cách đóng gói container. |
| [Cloudflare Quick Tunnel / cloudflared](https://github.com/cloudflare/cloudflared) (Apache-2.0) | Dùng làm nhà cung cấp HTTPS miễn phí cho trang nhận HTML tự host (không cần tài khoản); app tự tải binary chính thức khi cần, **không đóng gói** trong repo/exe. |

QRDrop chọn qbeam v3 vì có đặc tả bit-level, test vector đa ngôn ngữ, receiver tối ưu camera và đã chứng minh đạt 5–10 MB. Toàn bộ phần Rust (codec, container, fountain decoder, GUI, QR renderer, tiến trình/kết quả, i18n, theme, icon) là mã mới của QRDrop.
