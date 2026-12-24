# QRDrop v0.1.0 — Chia sẻ tệp ngoại tuyến qua mã QR

**Ngày phát hành:** 2026-12-24  
**Phiên bản:** `v0.1.0`  
**Nhánh:** `main`  
**Thương hiệu:** [secviva.com](https://secviva.com)

QRDrop gửi tệp từ máy tính sang điện thoại bằng lưới mã QR động, không cần Internet, Wi-Fi, Bluetooth hay cáp. Điện thoại tự quét tất cả mã trong lưới, kiểm tra SHA-256 và lưu tệp với đúng tên gốc.

## Điểm nổi bật

- **Sender Windows (Rust + egui):** chọn tệp hoặc kéo thả; tự phóng to; đếm ngược **5 giây** mặc định (đổi 0–30 giây); chọn **1 / 2 / 4 (mặc định) / 6 mã QR mỗi khung**; tốc độ **10–30 fps**; nút **Bắt đầu ngay**, **Tạm dừng**, **Kết thúc**, **< Quay lại** / `Esc`.
- **Theo dõi rõ ràng:** thanh tiến trình theo dữ liệu gốc, cảnh báo khi đủ 100%, màn hình kết quả tổng kết symbol nguồn/bù, thời gian phát và hướng dẫn kiểm tra điện thoại.
- **Giao diện:** Light/Dark, Tiếng Việt/English (mặc định Tiếng Việt), ghi công `secviva.com` ở Home, màn hình chuẩn bị và kết quả.
- **Nhận trên Android:** APK dựa trên qbeam v0.2.1 (Apache-2.0), CameraX + zxing-cpp, **không có quyền `INTERNET`**, icon launcher QRDrop, footer `secviva.com`, lưu vào `Downloads/QRDrop`.
- **Nhận bằng HTML offline:** `qrdrop-receiver.html` một tệp, zxing-wasm + codec qbeam v3; footer pill `secviva.com` căn giữa, tối ưu màn hình điện thoại.
- **Protocol qbeam v3 tương thích:** fountain code phân đoạn GF(2), CRC-32 mỗi khung, SHA-256 toàn tệp, gzip tự động khi có lợi, giữ nguyên tên tệp Unicode; hỗ trợ tới 256 MB.
- **Hiệu năng tham khảo** (tệp ngẫu nhiên, 30 fps, mô phỏng mất 20% symbol):
  - 5 MB: 126,9 s (1 mã) · 63,5 s (2 mã) · **31,7 s (4 mã)** · 21,1 s (6 mã)
  - 10 MB: 258,3 s (1 mã) · 129,2 s (2 mã) · **64,6 s (4 mã)** · 43,1 s (6 mã)
  - 10 MB văn bản nén được (gzip): ~4,5 s ở 4 mã
- **Kiểm thử:** `qrdrop-core` 4 + 10 test pass; `qrdrop-sender --lib` 5 test pass (round-trip QR cho cả 1/2/4/6 mã); browser e2e PASS (49.152 byte, đúng tên, SHA-256 khớp); APK build FOSS release thành công, `aapt2` xác nhận icon + chỉ quyền `CAMERA`.

## Tệp trong release

| Tệp | Mô tả | SHA-256 |
| --- | --- | --- |
| `qrdrop-v0.1.0.zip` | Gói đầy đủ (exe, APK, HTML, README, giấy phép, checksum) | xem `SHA256SUMS.txt` trong zip |
| `QRDrop.exe` | Ứng dụng gửi cho Windows (6.029.824 B) | `5831ab5c2ae9e27d4e11e393ee1d173fbb87a3e4390ecd7c1422441a20ac97bc` |
| `qrdrop-receiver.apk` | Receiver Android (10.394.939 B, ký debug) | `88511b0179d0e5dc0baa44fdeb83473c75e0cbcde9a39d5c5492d0a632e5e023` |
| `qrdrop-receiver.html` | Receiver HTML offline (1.346.966 B) | `37a73ff355e0113b304e2603270afddef63756e2a14377b89bef9ef7929253c3` |
| `SHA256SUMS.txt` | Checksum của 3 tệp chính | — |

## Cách dùng nhanh

1. Tải và chạy `QRDrop.exe` trên Windows, chọn tệp muốn gửi.
2. Trên điện thoại Android, cài `qrdrop-receiver.apk` (hoặc mở `qrdrop-receiver.html` bằng trình duyệt hỗ trợ camera), cấp quyền camera.
3. Chỉnh số mã QR, fps, đếm ngược nếu cần; bấm **Bắt đầu ngay** hoặc chờ hết đếm ngược; hướng camera vào toàn bộ lưới mã QR.
4. Khi máy tính hiện nút **Kết thúc**, bấm để xem kết quả. Điện thoại báo `Đã lưu <tên tệp>` sau khi kiểm tra SHA-256.

## Lưu ý

- Truyền một chiều: máy tính xác nhận **phía gửi đã phát đủ dữ liệu**; điện thoại xác nhận đã lưu và kiểm tra SHA-256. Sau 100%, sender tiếp tục phát mã bù tới khi bạn bấm **Kết thúc**.
- Tệp truyền qua QR **không được mã hóa** — không dùng cho dữ liệu nhạy cảm.
- APK ký bằng khóa debug Android (bản nội bộ); chưa cài thử trên thiết bị/emulator thật trong môi trường build.
- Tùy chọn Sáng/Tối và English áp dụng cho sender trên máy tính; receiver Android/HTML giữ giao diện tối/tiếng Việt.
- Giấy phép: MIT cho mã QRDrop; receiver dựa trên qbeam v0.2.1 theo Apache-2.0; font Be Vietnam Pro theo SIL OFL 1.1.

**Phát triển & ghi công:** [secviva.com](https://secviva.com)
