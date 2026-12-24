# QRDrop v0.2.0 — bản dựng sẵn

Chia sẻ một tệp bất kỳ giữa hai thiết bị bằng chuỗi mã QR, **không cần Internet, Wi-Fi, Bluetooth hay cáp**. Nhận lại đúng tệp, đúng tên gốc. Ghi công **secviva.com**.

**Mới ở v0.2.0:** tự host trang nhận qua **Cloudflare Quick Tunnel** và quét QR để mở trên điện thoại (không cần APK); hộp thoại chọn tệp luôn nổi trên app; tự động phóng to/thu nhỏ và tự chọn số mã QR theo kích thước cửa sổ.

## Tệp trong gói

| Tệp | Vai trò |
| --- | --- |
| `QRDrop.exe` | Ứng dụng gửi cho Windows (chọn tệp → phát lưới mã QR). Không cần cài đặt. |
| `qrdrop-receiver.apk` | Ứng dụng nhận cho Android (CameraX + zxing-cpp, **không có quyền INTERNET**), icon launcher QRDrop và pill `secviva.com` ở chân trang. |
| `qrdrop-receiver.html` | Trang nhận offline một tệp (mở bằng Chrome/Edge, cần quyền camera), pill `secviva.com` căn giữa ở chân trang, padding an toàn cho màn hình điện thoại. |
| `SHA256SUMS.txt` | Mã kiểm tra SHA-256 của 3 tệp trên. |
| `README.md`, `LICENSE`, `LICENSE-qbeam`, `THIRD_PARTY_NOTICES.md`, `OFL-BeVietnamPro.txt` | Hướng dẫn và giấy phép. |

## Bắt đầu nhanh

1. Trên máy tính: chạy `QRDrop.exe`. Chọn **Chọn tệp…** (hoặc kéo thả tệp, hoặc `QRDrop.exe "C:\duong-dan\tep.pdf"`).
2. Màn hình chuẩn bị hiện ra, tự phóng to:
   - **Đếm ngược 5 giây** (đổi 0–30 giây được) để bạn kịp hướng camera.
   - **Số mã QR mỗi khung**: 1 / 2 / **4 (mặc định)** / 6. Tất cả mã đều là một phần của cùng một tệp — chỉ cần đưa **cả lưới** vào khung hình, không phải chọn mã nào.
   - **Tốc độ** 10–30 fps. Bấm **Bắt đầu ngay** để bỏ qua đếm ngược.
3. Trên điện thoại Android: cài `qrdrop-receiver.apk` (hoặc mở `qrdrop-receiver.html` bằng trình duyệt hỗ trợ camera), cấp quyền camera, hướng vào màn hình máy tính.
4. Máy tính hiển thị **thanh tiến trình** (`Đang phát 42% dữ liệu gốc …`). Khi đủ 100%, thanh chuyển xanh, báo `Đã phát xong 100% dữ liệu gốc` và hiện nút **Kết thúc**; mã bù (repair) vẫn tiếp tục phát cho tới khi bạn bấm **Kết thúc** hoặc Tạm dừng.
5. Bấm **Kết thúc** để xem màn hình tổng kết: tên tệp, kích thước, số symbol (nguồn + bù), số mã QR/khung, thời gian phát. Có thể **Phát lại từ đầu**, **Tiếp tục phát bù**, hoặc **Về màn hình chính**.
6. Điện thoại kiểm tra SHA-256, lưu tệp vào `Downloads/QRDrop` với đúng tên gốc và báo `Đã lưu <tên>`.
7. **Không cài APK? Tự host trang nhận qua web:** trên Home bấm **Tự host trang nhận web (Cloudflare Tunnel)** → app mở server cục bộ chỉ phục vụ trang nhận HTML, tự tải `cloudflared` chính thức một lần (~55 MB) nếu chưa có, rồi hiện **mã QR URL HTTPS** `https://*.trycloudflare.com`. Quét QR trên điện thoại để mở trang nhận, cấp quyền camera, quay lại app bấm **Chọn tệp để chia sẻ**. Host vẫn chạy nền tới khi bấm **Dừng host** hoặc đóng app. **Tệp không đi qua Cloudflare** — chỉ trang HTML được host; dữ liệu vẫn truyền bằng chuỗi QR màn hình → camera. URL mới có thể cần 10–20 giây để DNS sẵn sàng.

## Tùy chọn trong ứng dụng gửi

- **Giao diện**: `Tối` (mặc định) / `Sáng` — nút ở thanh trên màn hình Home.
- **Ngôn ngữ**: `Tiếng Việt` (mặc định) / `English` — combobox cạnh nút giao diện; đổi cả tiêu đề cửa sổ.
- **< Quay lại** / `Esc`: từ màn hình chuẩn bị, đang phát, kết quả về màn hình chính; cửa sổ trở lại kích thước thường.
- **Space**: tạm dừng / tiếp tục; **F11**: phóng to / thu nhỏ; **Bắt đầu lại từ đầu** đưa ESI về 0.
- **Ghi công**: `secviva.com` (màu nhấn) hiển thị ở Home, màn hình chuẩn bị và kết quả của sender; pill `secviva.com` căn giữa ở chân trang của APK và HTML, có đường phân cách mảnh và màu ngọc lam đồng bộ giao diện.
- **Tự động theo cửa sổ**: chọn tệp → tự phóng to; **< Quay lại/Esc** khôi phục đúng trạng thái Home trước đó; trong lúc đếm ngược, cửa sổ lớn → 4 mã, cửa sổ thường → 2 mã, rất nhỏ → 1 mã (tự đổi khi kéo lớn/thu nhỏ, không reset đếm ngược; giữ lựa chọn tay/`QRDROP_COUNT`). Hộp thoại chọn tệp/lưu trang nhận gắn owner HWND của app nên luôn hiện **trên app**.
- Tùy chọn Sáng/Tối và ngôn ngữ áp dụng cho sender trên máy tính; receiver Android/HTML hiện giữ giao diện tối/tiếng Việt.

## Hiệu năng tham khảo

Tệp ngẫu nhiên không nén được, 30 fps, mô phỏng mất 20% symbol (chi tiết: `../tools/e2e/core-benchmark.txt`):

| Số mã / khung | KB/s danh nghĩa | 5 MB | 10 MB |
| --- | ---: | ---: | ---: |
| 1 mã (1×1) | 50,1 | 126,9 s | 258,3 s |
| 2 mã (2×1) | 100,2 | 63,5 s | 129,2 s |
| **4 mã (2×2, mặc định)** | **200,4** | **31,7 s** | **64,6 s** |
| 6 mã (3×2) | 300,6 | 21,1 s | 43,1 s |

10 MB tệp văn bản nén được (gzip còn ~0,77 MB): 4 mã @30 fps ≈ 4,5 s. Thực tế với camera tốt, 10 MB ở 4 mã thường khoảng 1,5–3 phút; nếu camera bắt kém, giảm xuống 2 mã hoặc giảm fps.

## Về thông báo “xong”

Kênh quang học là **một chiều** (màn hình → camera), nên máy tính không nhận được xác nhận từ điện thoại. Thanh tiến trình và thông báo `Đã phát xong 100%` phản ánh **phía gửi đã phát đủ dữ liệu gốc**; điện thoại mới là nơi xác nhận đã lưu tệp và kiểm tra SHA-256. Vì vậy sau 100% ứng dụng tiếp tục phát mã bù để điện thoại kịp nhận các khung bị lỡ; hãy bấm **Kết thúc** khi thấy điện thoại báo `Đã lưu …` (hoặc bấm **Tiếp tục phát bù** nếu chưa xong).

## Kiểm tra toàn vẹn và giấy phép

```powershell
Get-FileHash QRDrop.exe, qrdrop-receiver.apk, qrdrop-receiver.html -Algorithm SHA256
# hoặc: certutil -hashfile QRDrop.exe SHA256
```

Đối chiếu `SHA256SUMS.txt`:

- `QRDrop.exe`: `dddfa6f0661abc153588457cb7fd966ea5033ebc7cf0461af26c473854589d1e`
- `qrdrop-receiver.apk`: `88511b0179d0e5dc0baa44fdeb83473c75e0cbcde9a39d5c5492d0a632e5e023`
- `qrdrop-receiver.html`: `37a73ff355e0113b304e2603270afddef63756e2a14377b89bef9ef7929253c3`

`cloudflared` không nằm trong gói: app tự tải bản chính thức từ GitHub Cloudflare về `%LOCALAPPDATA%\QRDrop\bin\cloudflared.exe` khi bạn bấm host lần đầu (hoặc dùng `QRDROP_CLOUDFLARED` / bản đặt cạnh `QRDrop.exe` / trong `PATH`). Mã nguồn đầy đủ ở thư mục cha (`qrdrop/`). QRDrop phát hành theo MIT; phần receiver dựa trên qbeam v0.2.1 theo Apache-2.0 — xem `LICENSE`, `LICENSE-qbeam`, `THIRD_PARTY_NOTICES.md`.

**Lưu ý:** tệp truyền qua QR **không được mã hóa**; bất kỳ ai quay được màn hình đều đọc được. Không dùng cho dữ liệu nhạy cảm. APK ký bằng khóa debug Android (bản nội bộ). Receiver Android/HTML chưa hỗ trợ giao diện Sáng/Tối hay English. Cloudflare Quick Tunnel cần Internet để mở trang nhận, không đảm bảo uptime, URL đổi mỗi lần host; dữ liệu tệp vẫn không đi qua mạng.
