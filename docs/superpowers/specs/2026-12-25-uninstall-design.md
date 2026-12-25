# Lệnh "Gỡ ứng dụng" trong Vụt — thiết kế và kế hoạch

Trạng thái: hướng làm đã duyệt 2026-12-25.

## Mục đích

Gỡ ứng dụng khác ngay trong Vụt: gõ `gỡ`, chọn ứng dụng, xác nhận, trình gỡ gốc của nó chạy.

## Cách tiếp cận

- **Đã chọn:** lệnh riêng, danh sách lấy thẳng từ các khoá `Uninstall` trong registry và từ các gói Store. Mỗi mục có sẵn lệnh gỡ của chính nó nên không phải đoán.
- Nút gỡ trên từng kết quả ứng dụng: tiện hơn, nhưng phải ghép shortcut với mục gỡ, ghép sai là gỡ nhầm. Có thể thêm sau.
- Chỉ mở trang Ứng dụng đã cài đặt của Windows: đơn giản nhất, nhưng người dùng phải tìm lại từ đầu. Giữ làm hành động phụ.
- Không làm: quét file và registry còn sót, gỡ hàng loạt, gỡ im lặng.

## Hành vi

- Lệnh chỉ hiện khi có từ khoá (`gỡ`, `uninstall`, `gỡ cài đặt`…). `Enter` mở danh sách, gõ để lọc theo tên hoặc nhà phát hành, `Esc` về Tất cả.
- Cột phải: phiên bản, nhà phát hành, dung lượng, nguồn, thư mục cài.
- `Enter` luôn hỏi lại, ghi đủ tên và phiên bản, chọn sẵn Huỷ. Tên dài thì xuống dòng, không cắt.
- Ứng dụng desktop: chạy trình gỡ gốc, UAC do Windows tự hỏi. Mục MSI luôn dùng `msiexec /X{GUID}`, vì nhiều mục ghi `/I` (sửa/cài lại).
- Ứng dụng Store: gỡ cho tài khoản hiện tại qua `PackageManager`; hộp hỏi nói rõ dữ liệu của nó cũng mất.
- Ẩn: thành phần hệ thống, bản cập nhật, mục có `NoRemove`, mục không có lệnh gỡ; gói Store của hệ thống, framework, gói không có biểu tượng trong Start, gói "vỏ" của ứng dụng desktop, và Microsoft Store, App Installer, Windows Security.
- Sau khi gỡ, danh sách ứng dụng được quét lại mỗi lần mở Vụt trong 15 phút, vì nhiều trình gỡ chạy qua tiến trình khác nên không biết chắc lúc nào xong.
- Bật/tắt được trong Cài đặt › Tiện ích.

## Thành phần

| File | Việc |
|---|---|
| `src/uninstall.rs` (lõi) | `Raw` → `Entry`: lọc, tách lệnh, đường dẫn icon, nhãn, bỏ trùng |
| `src/win/packages.rs` | Đọc registry, liệt kê và gỡ gói Store |
| `src/ext/uninstall.rs` | Lệnh, danh sách, chi tiết, hành động |
| `src/ext/mod.rs` | `Tab::Uninstall` (không có trên thanh nhóm), `Op::RescanApps`, `Shared.installed`, `ADDONS` |
| `src/ui/app.rs` | Quét ở thread phụ, nhận kết quả, hộp hỏi nhiều dòng |

## Kế hoạch

1. Lõi `uninstall.rs` kèm test trên các dạng lệnh gỡ thật.
2. Đọc registry và gói Store; đối chiếu với danh sách của PowerShell.
3. Lệnh và màn hình, kèm test: có hỏi lại, không tự chạy, tắt được.
4. Bản dịch, HUONG-DAN.md, README.md.
5. Chạy toàn bộ test, build release, thử trên bản chạy riêng (không gỡ ứng dụng thật nào).
