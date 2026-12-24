# QRDrop Receiver

Trình nhận ngoại tuyến dạng một tệp HTML cho QRDrop: quét chuỗi mã QR (qbeam protocol v3) từ màn hình máy gửi,
ghép lại, xác minh SHA-256, giải nén nếu cần và lưu tệp với đúng tên gốc.

## Cách dùng

1. Mở `dist/qrdrop-receiver.html` trực tiếp trên điện thoại hoặc máy tính (nhấp đúp, hoặc kéo thả vào Chrome / Safari).
   Trang hoạt động hoàn toàn ngoại tuyến từ `file://` — không cần mạng, không tải dữ liệu lên máy chủ nào.
2. Nhấn **Bật camera** và cho phép trình duyệt truy cập camera (nếu trình duyệt hỏi).
3. Hướng camera vào các mã QR đang chạy trên màn hình máy gửi; cho mã chiếm đầy khung hình và giữ yên.
4. Nếu tệp được mã hóa, nhập cụm mật khẩu hiển thị trên máy gửi rồi nhấn **Giải mã**.
5. Tệp được lưu tự động với tên gốc sau khi kiểm tra toàn vẹn thành công.

Dùng Chrome hoặc Safari để có độ phân giải camera tốt nhất; Firefox trên Android bị giới hạn ở 640×480.
Trên máy tính, trang có thể không truy cập được camera khi mở bằng `file://` tùy trình duyệt; khi đó hãy phục vụ
tệp qua `https://` hoặc `http://localhost` (ví dụ `python -m http.server`) — trang không cần mạng cho chức năng giải mã.

## Cấu trúc

- `decoder_shell.html` — khung trang và CSS.
- `decoder_app.js` — logic camera, vòng quét khung hình, lưu tệp (tiếng Việt). Giữ nguyên hook kiểm thử
  `window.qbeamReceiver = { useStream, last }`.
- `decode_worker.js` — worker giải mã QR bằng zxing-cpp WASM.
- `qbeam3.js` — codec qbeam protocol v3 (giữ nguyên, không sửa).
- `vendor/` — `zxing-reader.js`, `zxing_reader.wasm`, `zxing-wasm.LICENSE`.
- `build.py` — gộp mọi thứ thành `dist/qrdrop-receiver.html`.
- `LICENSE` — giấy phép Apache-2.0 của qbeam.

## Dựng lại tệp HTML

Từ thư mục gốc của kho:

```bash
python receiver/build.py
```

Kết quả được ghi ra `dist/qrdrop-receiver.html` (không sửa tay tệp này).

## Ghi công

Trang nhận này dựa trên **qbeam** (qbeam protocol v3, mã nguồn mở theo giấy phép Apache-2.0).
Nó cũng nhúng zxing-wasm 3.1.4 (MIT) và zxing-cpp (Apache-2.0) đã biên dịch sang WebAssembly.
Xem `../THIRD_PARTY_NOTICES.md`, `LICENSE` và `vendor/zxing-wasm.LICENSE` để biết chi tiết.
