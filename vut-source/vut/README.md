# Vụt

Launcher native cho Windows 10/11: mở ứng dụng, tìm file, lịch sử clipboard, tính toán và chuyển đổi, ngày giờ và âm lịch, emoji, ghi chú.
Một file `.exe` khoảng 1 MB, viết bằng Rust + Win32 + Direct2D. Không webview, không runtime, không telemetry.

**Cách dùng: xem [HUONG-DAN.md](HUONG-DAN.md)**, hoặc gõ `hướng dẫn` trong app.

## Phím

| Phím | Việc |
|---|---|
| `Alt+Space` | Mở / ẩn (tự lùi sang `Ctrl+Alt+Space` nếu app khác đang giữ) |
| `Ctrl+Alt+V` | Mở thẳng lịch sử clipboard |
| `Ctrl+Alt+N` | Mở / đóng ghi chú gần nhất |
| `Tab`, `Shift+Tab` | Đổi nhóm, giữ nguyên từ khoá |
| `Enter`, `Ctrl+Enter` | Hành động chính, hành động phụ |
| `Ctrl+K` | Mọi hành động của mục đang chọn |
| `Ctrl+Shift+A` | Đặt alias cho mục đang chọn |
| `Ctrl+1…9` | Chạy nhanh mục thứ n |
| `Ctrl+T` | Lọc loại clipboard |
| `Ctrl+,` | Mở cửa sổ Cài đặt (cũng có trong menu khay) |

Xem và sửa ghi chú: gõ `ghi chú` › Tất cả ghi chú (hoặc nhóm Ghi chú), `Enter` để sửa.
Trong ghi chú: `Ctrl+N` mới, `Ctrl+P` danh sách, `Ctrl+T` luôn nổi, `Ctrl+Enter` việc cần làm, `Esc` đóng. Tự lưu.

## Tiện ích

Cài đặt › Tiện ích (hoặc gõ `extensions`) bật tắt từng tính năng. Tắt thì kết quả, nhóm, phím tắt và phần chạy nền của nó cùng dừng; dữ liệu vẫn giữ.

## Gỡ ứng dụng

Gõ `gỡ ứng dụng` (hoặc `uninstall`): danh sách lấy từ các khoá `Uninstall` trong registry và các gói Store của tài khoản này. `Enter` hỏi lại, rồi chạy trình gỡ gốc của ứng dụng.
Không quét file còn sót, không gỡ im lặng ứng dụng desktop. Xem danh sách Vụt đọc được: `cargo test --bin vut -- --ignored --nocapture lists_this_pc`.

## Alias

`Ctrl+Shift+A` trên một kết quả để đặt tên gõ tắt: `gc` cho Google Chrome. Gõ đúng alias thì kết quả đó đứng đầu. Quản lý ở Cài đặt › Alias (hoặc gõ `alias`).
Dùng được cho ứng dụng, lệnh, file, thư mục, ghi chú. Extension mới có mục ngoài các lệnh `cmd:`/`sys:` thì cài thêm `find()` và khai báo tiền tố khoá trong `Item::aliasable`.

## Quản lý cửa sổ

39 lệnh dời, đổi cỡ cửa sổ vừa dùng: gõ tên (`nửa trái`, `left half`, `khôi phục cửa sổ`) hoặc gán phím ở Cài đặt › Quản lý cửa sổ. Có bộ phím kiểu Rectangle, bấm lặp để đổi cỡ, khoảng hở, cỡ tự đặt.
Bảng lệnh và cách tính nằm ở `src/layout.rs` (test được trên mọi hệ điều hành); `src/win/winman.rs` dời cửa sổ thật. Chỗ khôi phục chỉ nhớ trong RAM, tối đa 64 cửa sổ.

## Tính toán

    (120+80)*3        15% of 80         200 + 10%         2^64-1
    5ft 11in to cm    100 c to f        1 GiB to MB       90 min to h
    100 usd to vnd    500k vnd to usd   255 to hex        0b1010 to dec
    24px to rem       2 chỉ to g        3 sào to m2       15% của 2tr

Tỷ giá lấy từ open.er-api.com, chỉ gọi khi bạn gõ phép đổi tiền, tối đa một lần mỗi 24 giờ. Đây là kết nối mạng duy nhất.

## Ngày giờ, âm lịch

    hôm nay           20/1 âm           tết               trung thu
    còn bao nhiêu ngày đến tết          từ 1/1/2026 đến 30/4/2026
    30 ngày nữa       in 2 weeks        100 ngày trước     2026-02-17 + 1 tháng
    giờ tokyo         9h sáng ở new york                    london 14:00

Âm lịch tính tại máy (kèm can chi). Giờ các thành phố có tính giờ mùa hè.

Gõ `lịch âm` để mở lịch tháng: bấm ngày xem chi tiết, `‹` `›`, lăn chuột hoặc `PgUp` `PgDn` đổi tháng, gõ ngày dương hay âm để nhảy tới. `Ctrl+T` đổi loại lịch: Việt Nam, Trung Quốc, Hàn Quốc, Nhật Bản (`lunar=vn|cn|kr|jp` trong `config.ini`); loại đã chọn dùng cho cả phần ngày giờ ở trên.
Lưới tháng vẽ ở `src/ui/month.rs`. Cách tính nằm ở `src/lunar.rs`, đối chiếu trong test với bảng của .NET (`testdata/lunar.txt`): Trung Quốc 1929–2100, Hàn Quốc 1912–2050, Nhật Bản 1960–2049.

## Tìm file

Nhóm **Tệp** (`Tab`) tìm theo tên trong Desktop, Documents, Downloads, Pictures, Videos, Music và các file mở gần đây.
Ở nhóm Tất cả, gõ từ 3 ký tự sẽ có vài file khớp nhất bên dưới ứng dụng. Thêm thư mục, lập lại chỉ mục trong Cài đặt › Tệp.
Chỉ mục nằm trong RAM, quét lại ở nền sau 15 phút; bỏ qua `node_modules`, `.git` và file ẩn/hệ thống.

Nhóm **Tệp** còn tìm được trên cả máy bằng chỉ mục có sẵn của phần mềm khác, chọn trong Cài đặt › Tệp › Tìm toàn máy (`engine=` trong config.ini, mặc định `arke`, tắt bằng `off`; `arke=0` của bản cũ vẫn được hiểu là tắt). Kết quả nằm trong phần **Toàn máy (…)**, bỏ những file đã hiện ở trên. Vụt không tự lập chỉ mục toàn máy và không cài hộ phần mềm nào; phần mềm không chạy thì phần này không hiện.

| `engine=` | Phần mềm | Vụt hỏi qua | Cần gì |
|---|---|---|---|
| `arke` | [Arke](https://github.com/Koimsurai/Arke), mã nguồn mở (AGPL-3.0) | named pipe của Arke (`win/arke.rs`) | Arke đang chạy; bản portable dùng tên pipe khác, chưa hỗ trợ |
| `goz` | goz, mã nguồn mở (MIT) | pipe `goz-v1` (`goz.rs`, `win/engine.rs`) | dịch vụ `goz` đang chạy; đã thử với 0.7.2 |
| `everything` | [Everything](https://www.voidtools.com), miễn phí, mã nguồn đóng | `WM_COPYDATA`, `QUERY2` (`everything.rs`, `win/everything.rs`) | Everything 1.4 trở lên đang chạy; mới thử với cửa sổ giả theo `everything_ipc.h`, chưa thử với bản thật |

Arke tự xếp theo độ khớp và tự bỏ file rác. goz và Everything thì không, nên Vụt lấy 1.000 file mới sửa nhất có khớp, bỏ các thư mục như `WinSxS`, `node_modules`, `.git`, rồi tự xếp hạng còn 50 (`engine.rs`). Với từ khoá khớp hơn 1.000 file, file cũ có thể không hiện: gõ thêm chữ.
Arke chỉ cam kết định dạng JSON, không cam kết cách gói tin qua pipe; bản sau có đổi thì phần này tự biến mất chứ không báo lỗi. Vụt chỉ gửi từ khoá cho goz khi pipe do hệ thống hoặc quản trị viên tạo.

## Text đang chọn

Bôi đen text ở ứng dụng khác rồi mở Vụt: có sẵn Dịch (mở Google Dịch), Tìm trên web, Tạo ghi chú, Mở liên kết, hoặc kết quả nếu là phép tính.
Đọc bằng UI Automation, không gửi `Ctrl+C`, không đụng clipboard. Text chỉ rời máy khi bạn chọn Dịch hoặc Tìm.

## Đổi định dạng cho Teams

Gõ `teams`: đổi text đang bôi đen, không có thì text trong clipboard, thành HTML để `Ctrl+V` vào Teams, Outlook, Word. Nhận bảng (│ ┌ ├, `+---+`, Markdown), tiêu đề, danh sách, trích dẫn, khối code, chữ đậm, link; bỏ mã màu và nối các dòng bị terminal ngắt.
Cách nhận dạng nằm ở `src/teams.rs`, chạy tại máy. Clipboard có cả HTML lẫn text gốc.

## Emoji và ký tự

Gõ `:` rồi từ khoá, tiếng Việt hay tiếng Anh: `:cười`, `:tim`, `:mũi tên`, `:euro`, `:đồng`. `Enter` dán, `Ctrl+Enter` copy.

## Giao diện

Bảy bộ màu: Theo Windows, Mực, Sáng, Kính lỏng (nền mờ trong suốt, chỉnh độ phủ Trong/Vừa/Mờ), Đêm xanh, Hoa đào, Cà phê.
Đổi trong Cài đặt › Giao diện, hoặc gõ tên bộ màu ở launcher (ví dụ `kính`).

## Dữ liệu

- `%LOCALAPPDATA%\Vut\clipboard`: lịch sử, mã hoá XChaCha20-Poly1305, khoá niêm phong bằng DPAPI của tài khoản Windows.
- `Documents\Vut Notes`: ghi chú, file `.md` thường. Đổi chỗ bằng `notes_dir=` trong `config.ini`.
- `%LOCALAPPDATA%\Vut\aliases.tsv`: alias, mỗi dòng `alias⇥khoá⇥tiêu đề`.
- `%LOCALAPPDATA%\Vut\config.ini`: cài đặt. Vài khoá không có trên giao diện:
  - `clip_ignore=KeePass.exe,…` không ghi clipboard từ các app này
  - `search_url=https://duckduckgo.com/?q=%s` đổi máy tìm kiếm
  - `translate_url=https://…?tl=%t&text=%s` đổi trang dịch (`%t` là `vi` hoặc `en`)
  - `trace=1` ghi thời gian mở cửa sổ ra `trace.log`

Nội dung mà trình quản lý mật khẩu đánh dấu là riêng tư thì không được lưu.

## Build

    cargo test --lib        # phần lõi, chạy trên mọi hệ điều hành
    cargo test -- --ignored # dời vài cửa sổ thử trên màn hình thật, hỏi Arke và goz đang chạy; cần Windows
    cargo build --release   # trên Windows, cần Rust và VS Build Tools (có Windows SDK)
    cargo run --release --example bench [thư mục…]   # đo chỉ mục file, tìm kiếm, ngày giờ, emoji

Cross-compile từ Linux/macOS: cài `mingw-w64` rồi `cargo build --release --target x86_64-pc-windows-gnu`.

## Hiệu năng

- Để yên trong khay: 0% CPU (không có timer chạy nền). Vài giây sau khi ẩn cửa sổ, Vụt trả heap trống và working set cho Windows.
- Chỉ mục file khoảng 160 byte mỗi mục. Ví dụ 29.000 mục: quét khoảng 0,16 giây, chiếm khoảng 4,5 MB, tìm khoảng 1,3 ms mỗi phím gõ.
- Quét file dùng thông tin có sẵn từ lần liệt kê thư mục, không mở từng file; chạy ở luồng ưu tiên thấp.

## Thêm extension

Tạo `src/ext/ten.rs`, `impl Extension`, thêm một dòng vào `ADDONS` trong `src/ext/mod.rs` (tên, mô tả, icon, khoá config). Extension tự có công tắc trong Cài đặt › Tiện ích. Ví dụ ngắn nhất:

```rust
use super::*;

pub struct Uuid;
impl Extension for Uuid {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        q.score("Generate UUID").map(|s| {
            Item::new("cmd:uuid", Icon::Glyph(Glyph::Key, Hue::La), "Generate UUID", || {
                vec![act("Copy", |c| { c.copy(new_uuid()).hide(); })]
            }).section(tr("Commands")).score(s)
        }).into_iter().collect()
    }
}
```

Muốn có tab riêng thì cài thêm `tab()`, `list()` và `detail()`; xem `clipboard.rs`.

## Thêm ngôn ngữ

Chép `lang/vi.txt` thành `lang/xx.txt`, dịch vế phải, thêm một dòng vào `LANGS` trong `src/i18n.rs`. `cargo test --lib` báo chuỗi còn thiếu.
