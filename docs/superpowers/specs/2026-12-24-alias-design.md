# Alias cho kết quả trong Vụt — thiết kế và kế hoạch

Trạng thái: đã duyệt 2026-12-24, kèm yêu cầu thêm trang quản lý alias trong Cài đặt.

## Mục đích

Tự đặt tên gõ tắt cho một kết quả: gõ `gc` rồi `Enter` mở Google Chrome.

## Cách tiếp cận

- **Đã chọn:** gán ngay trên kết quả (`Ctrl+K` › Đặt alias…, `Ctrl+Shift+A`), cộng trang Alias trong Cài đặt để xem, đổi, xoá.
- Khai báo trong `config.ini`: ít việc, nhưng phải sửa file bằng tay.
- Không làm: alias kèm tham số (`yt mèo`), nhiều alias cho một mục, tự chạy khi gõ đúng alias.

## Hành vi

- Gán được: ứng dụng, lệnh hệ thống, lệnh của Vụt, file, thư mục, ghi chú. Không gán: kết quả tính toán, clipboard, tìm web, emoji, dòng "Tạo ghi chú từ từ khoá".
- Ô tìm kiếm thành ô nhập alias. `Enter` lưu, để trống là xoá, `Esc` huỷ; xong thì trả lại từ khoá cũ.
- So khớp không phân biệt hoa thường và dấu. Đúng alias: đứng đầu tab Tất cả, trên cả máy tính, URL và emoji. Phần đầu alias: vẫn hiện, ưu tiên hơn khớp phần đầu tên.
- Alias đã có mục khác dùng: báo tên mục đó, không ghi đè.
- Tiện ích đang tắt thì alias của nó không có tác dụng, nhưng vẫn được giữ.
- Tối đa 24 ký tự.

## Thành phần

| File | Việc |
|---|---|
| `src/alias.rs` (lõi) | `Aliases`: đọc/ghi `aliases.tsv` (`alias⇥key⇥tiêu đề`), kiểm tra trùng, khớp theo từ khoá |
| `src/ext/mod.rs` | `Extension::find(key)` dựng lại một mục theo khoá; `Query::any()`; `Item::aliasable()` |
| `src/ui/app.rs` | Hành động, chế độ nhập alias, xếp hạng, nhãn alias cạnh tên |
| `src/ui/setwin.rs` | Mục Alias: đổi tại chỗ, nút Xoá, phím `Del` |

## Kế hoạch

1. Lõi `alias.rs` kèm test: trùng, khớp bỏ dấu, lưu và đọc lại, file hỏng, ký tự tab.
2. `find` cho từng extension kèm test: tìm được mục dù từ khoá không khớp tên; tiện ích tắt thì không.
3. Chế độ nhập trong launcher.
4. Trang Alias trong Cài đặt.
5. Bản dịch, HUONG-DAN.md, README.md; chạy test và thử trên app thật.
