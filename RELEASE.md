# QRDrop v0.2.0 — Web receiver tự host + cửa sổ thông minh

**Ngày phát hành:** 2026-12-24  
**Phiên bản:** `v0.2.0`  
**Nhánh:** `main`  
**Thương hiệu:** [secviva.com](https://secviva.com)

QRDrop gửi tệp từ máy tính sang điện thoại bằng lưới mã QR động, không cần Internet/Wi-Fi/Bluetooth/cáp cho dữ liệu tệp. Bản v0.2.0 bổ sung khả năng **tự host trang nhận qua web bằng Cloudflare Quick Tunnel**, sửa hộp thoại chọn tệp luôn nổi trên app, và tự động thích ứng khi phóng to/thu nhỏ cửa sổ.

## Mới trong v0.2.0

- **Tự host trang nhận qua web (Cloudflare Quick Tunnel, miễn phí, không cần tài khoản):**
  - Từ Home bấm **Tự host trang nhận web (Cloudflare Tunnel)** → app mở server cục bộ chỉ phục vụ trang nhận HTML, tự tìm `cloudflared` (biến `QRDROP_CLOUDFLARED`, cạnh exe, cache `%LOCALAPPDATA%\QRDrop\bin\cloudflared.exe`, `PATH`) và nếu chưa có sẽ tải bản chính thức từ GitHub Cloudflare một lần (~56 MB, không cần admin).
  - Màn hình **Web Receiver** hiển thị **mã QR lớn của URL HTTPS** `https://<tên>.trycloudflare.com` để quét trên điện thoại, kèm **Sao chép URL**, **Mở trên máy tính**, **Dừng host**, **Chọn tệp để chia sẻ**.
  - Host vẫn chạy nền khi chuyển sang màn hình chuẩn bị/phát QR; tự dừng khi bấm **Dừng host** hoặc đóng app.
  - **Tệp không đi qua Cloudflare hay server**: chỉ trang nhận HTML tĩnh được host; dữ liệu tệp vẫn chỉ truyền bằng chuỗi QR màn hình → camera. Server cục bộ chỉ có `/`, `/qrdrop-receiver.html`, `/healthz`, không có endpoint upload.
  - URL mới có thể cần 10–20 giây cho DNS/HTTPS; nếu lỗi Cloudflare, app hiển thị lỗi và giữ URL local `http://127.0.0.1:<port>`.
- **Hộp thoại chọn tệp luôn nằm trên app:** `rfd::FileDialog` được gắn owner HWND của QRDrop (`set_parent` + `raw-window-handle`), sửa lỗi hộp thoại **Chọn tệp** và **Lưu trang nhận…** bị chìm dưới cửa sổ app. Đã kiểm chứng: dialog `#32770` có `owner = HWND QRDrop`, là foreground window và phủ lên app.
- **Tự động phóng to / thu nhỏ theo cửa sổ:**
  - Đồng bộ trạng thái thật của cửa sổ Windows (maximize/restore/resize/minimize từ thanh tiêu đề), nhãn **Phóng to/Thu nhỏ (F11)** luôn đúng.
  - Chọn tệp → tự phóng to; **< Quay lại/Esc** → khôi phục đúng trạng thái Home trước đó (maximized hoặc cửa sổ thường).
  - Trong lúc đếm ngược, nếu chưa tự chọn số mã: cửa sổ lớn/maximized → **4 mã (2×2)**, cửa sổ thường → **2 mã (2×1)**, rất nhỏ → **1 mã (1×1)**. Kéo lớn/thu nhỏ qua lại tự đổi số mã mà **không reset đếm ngược**; đã chọn tay hoặc `QRDROP_COUNT` thì giữ nguyên.

## Tính năng từ v0.1.0

- **Sender Windows (Rust + egui):** chọn tệp/kéo thả; đếm ngược **5 giây** mặc định (0–30 s); **1 / 2 / 4 (mặc định) / 6 mã QR mỗi khung**; **10–30 fps**; **Bắt đầu ngay**, **Tạm dừng**, **Kết thúc**; **< Quay lại/Esc**; thanh tiến trình; cảnh báo 100%; màn hình kết quả; Light/Dark; Tiếng Việt/English.
- **Nhận trên Android:** APK dựa trên qbeam v0.2.1 (Apache-2.0), CameraX + zxing-cpp, **không có quyền `INTERNET`**, icon launcher QRDrop, footer `secviva.com`, lưu vào `Downloads/QRDrop`.
- **Nhận bằng HTML offline:** `qrdrop-receiver.html` một tệp, zxing-wasm + codec qbeam v3, footer pill `secviva.com`, tối ưu màn hình điện thoại.
- **Protocol qbeam v3 tương thích:** fountain code phân đoạn GF(2), CRC-32 mỗi khung, SHA-256 toàn tệp, gzip tự động, giữ tên Unicode, tối đa 256 MB.
- **Hiệu năng tham khảo** (ngẫu nhiên, 30 fps, mất 20% symbol): 5 MB = 31,7 s @4 mã; 10 MB = 64,6 s @4 mã; 10 MB văn bản gzip ≈ 4,5 s.
- **Kiểm thử:** `qrdrop-core` 4 + 10 test pass; `qrdrop-sender --lib` 10 test pass (QR roundtrip 1/2/4/6 mã, URL QR, local HTTP server, parser tunnel, auto count); browser e2e PASS (49.152 byte, đúng tên, SHA-256); `host_smoke` tạo Cloudflare Tunnel thật và tải đúng 1.346.966 byte trang nhận qua URL công khai; hộp thoại có owner đúng; auto 4↔2 mã khi restore/maximize cửa sổ.

## Tệp trong release

| Tệp | Mô tả | SHA-256 |
| --- | --- | --- |
| `qrdrop-v0.2.0.zip` | Gói đầy đủ (exe, APK, HTML, README, RELEASE, giấy phép, checksum) | xem ghi chú bên dưới |
| `QRDrop.exe` | Ứng dụng gửi Windows v0.2.0 (6.151.680 B) | `dddfa6f0661abc153588457cb7fd966ea5033ebc7cf0461af26c473854589d1e` |
| `qrdrop-receiver.apk` | Receiver Android (10.394.939 B, ký debug) | `88511b0179d0e5dc0baa44fdeb83473c75e0cbcde9a39d5c5492d0a632e5e023` |
| `qrdrop-receiver.html` | Receiver HTML offline (1.346.966 B) | `37a73ff355e0113b304e2603270afddef63756e2a14377b89bef9ef7929253c3` |
| `SHA256SUMS.txt` | Checksum của 3 tệp chính | — |

## Cách dùng nhanh

1. Chạy `QRDrop.exe`, chọn tệp muốn gửi.
2. Trên điện thoại: dùng **QRDrop Receiver APK**, **HTML offline**, hoặc **Web Receiver**: bấm **Tự host trang nhận web (Cloudflare Tunnel)** trên Home, quét QR URL HTTPS trên điện thoại, cấp quyền camera, rồi quay lại app bấm **Chọn tệp để chia sẻ**.
3. Chỉnh số mã/fps/đếm ngược nếu cần; hướng camera vào toàn bộ lưới QR.
4. Bấm **Kết thúc** khi máy tính báo đủ 100% (điện thoại xác nhận `Đã lưu <tên tệp>`).

## Lưu ý

- Truyền một chiều: máy tính xác nhận phía gửi đã phát đủ dữ liệu; điện thoại xác nhận đã lưu và kiểm tra SHA-256.
- Tệp truyền qua QR **không được mã hóa** — không dùng cho dữ liệu nhạy cảm.
- Cloudflare Quick Tunnel cần Internet để mở trang nhận, không đảm bảo uptime, URL đổi mỗi lần host, chịu điều khoản Cloudflare; `cloudflared` được tải chính thức khi cần và không đóng gói trong repo/exe.
- APK ký bằng khóa debug Android (bản nội bộ); chưa cài thử trên thiết bị/emulator thật trong môi trường build.
- Giấy phép: MIT cho mã QRDrop; receiver dựa trên qbeam v0.2.1 theo Apache-2.0; font Be Vietnam Pro theo SIL OFL 1.1; cloudflared (tải khi dùng) theo Apache-2.0.

**Phát triển & ghi công:** [secviva.com](https://secviva.com)
