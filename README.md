# Vụt

Native launcher tương tự Raycast, Tinycast, dành cho Windows.

Nhấn `Alt+Space` ở bất kỳ đâu, gõ thứ bạn cần, nhấn `Enter`: mở ứng dụng, tìm file, xem lại clipboard, tính toán, quản lý cửa sổ, ghi chú.

Viết bằng Rust + Win32 + Direct2D, chạy trên Windows 10/11. Một file `.exe` khoảng 1,5 MB, không webview, không runtime, không telemetry.

## Tính năng

- **Mở nhanh**: ứng dụng, địa chỉ web, lệnh hệ thống; đặt alias riêng; gỡ ứng dụng.
- **Tìm file** theo tên, có thể tìm toàn máy qua Arke, goz hoặc Everything.
- **Lịch sử clipboard** mã hoá trên máy.
- **Tính toán**: phép tính, đổi đơn vị, đổi tiền, hiểu cả `15% của 2tr` hay `2 chỉ to g`.
- **Ngày giờ và âm lịch**: Việt Nam, Trung Quốc, Hàn Quốc, Nhật Bản; giờ các thành phố.
- **Quản lý cửa sổ**: 39 lệnh dời, đổi cỡ, gán được phím tắt.
- **Ghi chú** lưu thành file `.md` thường.
- **Text đang chọn**: dịch, tìm trên web, tạo ghi chú, đổi định dạng để dán vào Teams.
- **Emoji và ký tự**: gõ `:` rồi từ khoá tiếng Việt hoặc tiếng Anh.

Kết nối mạng duy nhất của Vụt là lấy tỷ giá khi bạn đổi tiền.

## Tải về

Lấy bản mới nhất ở [Releases](https://github.com/duccuong2808/vut/releases/latest):

| File | Dùng khi |
|---|---|
| `vut-…-setup.exe` | **Nên dùng.** Bộ cài: có shortcut trong Start Menu, gỡ được trong Settings của Windows, không cần quyền quản trị |
| `vut-…-portable.exe` | Chạy thẳng, không cài. Để file ở chỗ cố định trước khi bật *Chạy cùng Windows* |

File chưa được ký số nên SmartScreen có thể cảnh báo ở lần mở đầu tiên. `SHA256SUMS.txt` để đối chiếu file tải về.

Cài bản mới đè lên bản cũ là nâng cấp. Gỡ Vụt không xoá ghi chú, cài đặt và lịch sử clipboard.

## Nên dùng kèm: Arke

[Arke](https://github.com/Koimsurai/Arke) là trình quản lý file mã nguồn mở (AGPL-3.0) cho Windows, cũng viết bằng Rust. Nên dùng để thay File Explorer: nhanh, có tab, chia đôi khung và xem trước file.

Arke có sẵn chỉ mục file của cả máy. Khi Arke đang chạy, nhóm **Tệp** của Vụt tự tìm được trên toàn máy, không cần chỉnh gì thêm.

- Dùng bản cài đặt (`arke-setup.exe`); Vụt chưa hỗ trợ bản portable.
- Chỉ tải từ [GitHub Releases của Arke](https://github.com/Koimsurai/Arke/releases). Tác giả Arke cảnh báo có trang giả mạo phát tán mã độc.

## Build từ mã nguồn

Cần Windows, Rust và VS Build Tools (có Windows SDK). Chạy trong PowerShell:

```powershell
cd vut-source\vut
cargo build --release
cd ..
.\install-vut.ps1
```

Script chép `vut.exe` vào `%LOCALAPPDATA%\Programs\Vut`, tạo shortcut trong Start Menu rồi mở Vụt.

Build từ Linux hoặc macOS: cài `mingw-w64` và target Rust, rồi chạy trong `vut-source/vut`:

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Chạy test phần lõi trên mọi hệ điều hành:

```bash
cargo test --lib
```

## Cấu trúc

| Đường dẫn | Nội dung |
|---|---|
| `vut-source/vut/` | Mã nguồn Rust |
| `vut-source/install-vut.ps1` | Cài bản vừa build |
| `vut-source/installer/` | Bộ cài (Inno Setup) và script cài, gỡ thử |
| `vut-source/check-vut.ps1` | Kiểm tra bản đã cài có mở được cửa sổ Cài đặt không |
| `vut-source/measure-vut.ps1` | Đo RAM và CPU khi Vụt để yên |
| `docs/` | Tài liệu thiết kế |

## Tài liệu

- [Hướng dẫn sử dụng](vut-source/vut/HUONG-DAN.md)
- [Tài liệu kỹ thuật](vut-source/vut/README.md): phím tắt, dữ liệu, hiệu năng, cách thêm extension và ngôn ngữ
