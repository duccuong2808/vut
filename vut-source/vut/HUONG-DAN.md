# Hướng dẫn sử dụng Vụt

Vụt là ô tìm kiếm nhanh cho Windows: mở ứng dụng, tìm file, xem lại những gì đã copy, tính toán, tra ngày âm lịch, chèn emoji và ghi chú. Mọi thứ đều bắt đầu từ một phím tắt.

Mở lại hướng dẫn này bất cứ lúc nào: gõ `hướng dẫn` vào ô tìm kiếm, chuột phải biểu tượng Vụt ở khay hệ thống › **Hướng dẫn sử dụng**, hoặc **Cài đặt › Hướng dẫn sử dụng** (có nút mở bản đầy đủ này trong trình duyệt, không cần mạng). Lần chạy đầu tiên, Vụt tự mở hướng dẫn.

---

## 1. Bắt đầu

1. Mở Vụt từ Start Menu. App chạy ngầm, biểu tượng nằm ở khay hệ thống (góc phải thanh taskbar).
2. Ở bất kỳ ứng dụng nào, nhấn **`Alt+Space`** để mở ô tìm kiếm. Nhấn lại hoặc **`Esc`** để ẩn.
3. Gõ thứ bạn cần. Kết quả hiện ngay khi gõ, chọn bằng **`↑` `↓`**, chạy bằng **`Enter`**.

> Nếu ứng dụng khác đã chiếm `Alt+Space`, Vụt tự chuyển sang `Ctrl+Alt+Space`. Đổi phím trong **Cài đặt › Phím tắt**.

### Phím dùng mọi lúc

| Phím | Việc |
|---|---|
| `Alt+Space` | Mở / ẩn Vụt |
| `↑` `↓`, `Enter` | Chọn kết quả và chạy |
| `Ctrl+Enter` | Hành động phụ (ví dụ Copy thay vì Dán) |
| `Ctrl+K` | Xem mọi hành động của kết quả đang chọn |
| `Ctrl+Shift+A` | Đặt alias (tên gõ tắt) cho kết quả đang chọn |
| `Ctrl+1` … `Ctrl+9` | Chạy ngay kết quả thứ 1 đến 9 |
| `Tab`, `Shift+Tab` | Đổi nhóm: Tất cả, Clipboard, Tính toán, Ghi chú, Tệp |
| `Ctrl+Backspace` | Xoá từ cuối |
| `Ctrl+,` | Mở cửa sổ Cài đặt |
| `Esc` | Ẩn Vụt, quay lại ứng dụng đang dùng |

---

## 2. Mở ứng dụng, web, lệnh hệ thống

- Gõ vài chữ của tên ứng dụng: `word`, `chrome`, `code`… rồi `Enter`. `Ctrl+K` có thêm *Mở bằng quyền Administrator*, *Mở thư mục chứa ứng dụng*.
- Gõ địa chỉ web như `github.com` để mở trong trình duyệt, hoặc chọn dòng tìm trên mạng cho bất kỳ từ khoá nào.
- Lệnh hệ thống: `lock` (khoá máy), `sleep`, `restart`, `shutdown`, `empty recycle bin`. Khởi động lại và tắt máy luôn hỏi xác nhận trước.

### Gỡ ứng dụng

1. Gõ `gỡ ứng dụng` (hoặc `uninstall`) rồi `Enter` để mở danh sách ứng dụng đã cài.
2. Gõ tên để lọc, chọn ứng dụng rồi `Enter`. Vụt hỏi lại kèm tên và phiên bản, chọn sẵn **Huỷ**.
3. Đồng ý thì trình gỡ của chính ứng dụng đó chạy. Windows có thể hỏi quyền quản trị.

- Ứng dụng từ Microsoft Store được gỡ ngay sau khi bạn đồng ý, dữ liệu của nó trên máy cũng mất.
- Vụt không dọn file hay registry mà trình gỡ để lại.
- Thành phần hệ thống và ứng dụng không cho gỡ (như Microsoft Edge) không có trong danh sách. `Ctrl+Enter` mở trang *Ứng dụng đã cài đặt* của Windows.

### Đặt alias

Alias là tên gõ tắt của riêng bạn. Đặt `gc` cho Google Chrome thì lần sau gõ `gc` rồi `Enter` là mở.

1. Chọn kết quả, nhấn **`Ctrl+Shift+A`** (hoặc `Ctrl+K` › **Đặt alias…**).
2. Gõ alias vào ô tìm kiếm, `Enter` để lưu, `Esc` để huỷ. Để trống rồi `Enter` là xoá alias.

- Đặt được cho ứng dụng, lệnh hệ thống, lệnh của Vụt, file, thư mục và ghi chú. Mỗi thứ một alias, dài tối đa 24 ký tự.
- Ở nhóm **Tất cả**, gõ đúng alias thì kết quả đó luôn đứng đầu; mới gõ phần đầu alias cũng đã hiện. Không phân biệt hoa thường và dấu.
- Alias đã dùng cho thứ khác thì Vụt báo và không ghi đè.
- Alias không tự chạy: tắt máy hay khởi động lại vẫn cần `Enter` và xác nhận.
- Xem, đổi, xoá tất cả alias ở **Cài đặt › Alias**, hoặc gõ `alias` trong ô tìm kiếm.

### Dùng text đang bôi đen

Bôi đen text ở ứng dụng bất kỳ rồi nhấn `Alt+Space`, không cần copy. Nhóm **Đang chọn** hiện ở đầu danh sách:

- **Dịch**: mở Google Dịch trong trình duyệt. Tiếng Việt dịch sang tiếng Anh, tiếng khác dịch sang tiếng Việt; `Ctrl+Enter` để dịch chiều ngược lại. Đoạn quá dài thì Vụt copy sẵn, bạn nhấn `Ctrl+V` trên trang dịch.
- **Tìm trên web**, **Tạo ghi chú từ đoạn này**. Bôi đen địa chỉ web thì có **Mở liên kết** thay cho Dịch.
- Bôi đen phép tính như `(120+80)*3` thì kết quả hiện luôn.

Text chỉ được gửi ra trình duyệt khi bạn chọn Dịch hoặc Tìm. Bắt đầu gõ thì nhóm này ẩn đi. Tắt ở **Cài đặt › Tiện ích › Đang chọn**.

> Vụt đọc text qua UI Automation của Windows nên không đụng tới clipboard, nhưng không phải ứng dụng nào cũng hỗ trợ. Ứng dụng tự vẽ chữ hoặc chạy bằng quyền Administrator thường không đọc được; trình duyệt có thể cần mở Vụt lần thứ hai mới nhận. Đoạn dài hơn 50.000 ký tự thì bỏ qua.

### Đổi định dạng cho Teams

Text copy từ terminal hay file Markdown dán vào Teams thường vỡ bảng, mất danh sách. Lệnh này đổi nó thành bảng, danh sách, tiêu đề thật; dán vào Outlook, Word cũng được.

1. Bôi đen text rồi nhấn `Alt+Space`. Hoặc copy text như thường rồi mở Vụt.
2. Chọn **Đổi định dạng cho Teams** (hoặc gõ `teams`), nhấn `Enter`. Kết quả tự vào clipboard.
3. Sang Teams nhấn `Ctrl+V`.

- Có text đang bôi đen thì Vụt đổi text đó, không có thì đổi text trong clipboard. Dòng chữ nhỏ dưới tên lệnh hiện mấy chữ đầu và số dòng của text sắp đổi, ví dụ *Trong clipboard: “Tên Giá Bút 5” · 5 dòng*.
- Đang đứng ở ô chat Teams với text đã copy: `Ctrl+Enter` để đổi và dán luôn.
- Nhận ra bảng (kẻ khung, kiểu MySQL, Markdown), tiêu đề, danh sách, trích dẫn, khối code, cây thư mục, **chữ đậm**, `code`, liên kết. Câu bị terminal ngắt dòng được nối lại.
- Ứng dụng không nhận định dạng thì vẫn dán ra text gốc.

### Quản lý cửa sổ

Dời và đổi cỡ cửa sổ bạn vừa dùng mà không cần chuột: mở Vụt, gõ tên lệnh rồi `Enter`. Hoặc gán phím tắt để không phải mở Vụt.

| Nhóm | Lệnh |
|---|---|
| Nửa, góc | `nửa trái`, `nửa phải`, `nửa trên`, `nửa dưới`, `góc trên trái`… |
| Phần ba, phần tư | `một phần ba đầu`, `hai phần ba cuối`, `ba phần tư đầu`… |
| Kích thước | `phóng to`, `gần đầy màn hình`, `cỡ vừa phải`, `cao hết màn hình`, `căn giữa`, `nửa giữa`, `to hơn`, `nhỏ hơn` |
| Di chuyển | `dời sang trái`, `dời sát mép phải`, `chuyển sang màn hình sau`… |
| Khác | `khôi phục cửa sổ`, `bật tắt toàn màn hình`, `sang desktop sau` |

- **Khôi phục cửa sổ** trả về chỗ trước lần đầu Vụt dời nó, dù sau đó bạn đã chạy nhiều lệnh. Bạn tự kéo cửa sổ thì chỗ mới đó thành chỗ khôi phục.
- Màn hình xoay dọc: các lệnh phần ba, phần tư, nửa giữa chia theo hàng thay vì cột.
- Cửa sổ có cỡ tối thiểu lớn hơn chỗ được chia, hoặc không đổi cỡ được, thì giữ cỡ của nó và canh về đúng phía.

Ở **Cài đặt › Quản lý cửa sổ** (hoặc gõ `quản lý cửa sổ`):

- **Bộ phím có sẵn**: bấm **Áp dụng** để dùng `Ctrl+Alt` với mũi tên (nửa màn hình), `U` `I` `J` `K` (bốn góc), `D` `F` `G` (phần ba), `E` `T` (hai phần ba), `Enter` (phóng to), `C` (căn giữa), `=` `-` (to, nhỏ), `Backspace` (khôi phục); `Ctrl+Alt+Win` với `←` `→` để chuyển màn hình. Đang dùng phím nào ở lệnh khác của Vụt thì phím đó được bỏ qua. Ban đầu chưa có phím nào được gán.
- **Bấm lặp lại**: bấm lại Nửa trái/phải/trên/dưới để đổi qua ½, ⅓, ⅔, hoặc để đi lần lượt qua các màn hình.
- **Khoảng hở** từ 0 đến 64 pixel, đều nhau giữa các cửa sổ và ở mép màn hình. Có khoảng hở thì Phóng to lấp đầy màn hình trừ khoảng hở, không dùng chế độ phóng to của Windows.
- **Cỡ tự đặt**: đặt tên, chiều rộng, chiều cao (phần trăm hoặc pixel) và vị trí; sau đó gõ tên để dùng, hoặc gán phím.

> Không dời được: ứng dụng chạy quyền Administrator, cửa sổ đang toàn màn hình, đang thu nhỏ. *Bật tắt toàn màn hình* là gửi `F11`, nên chỉ có tác dụng với ứng dụng hỗ trợ phím này (trình duyệt, Explorer, VS Code…).

## 3. Lịch sử clipboard

Mọi thứ bạn copy (chữ, ảnh, liên kết, file) được lưu lại, mã hoá trên máy, không tải lên đâu cả.

| Phím | Việc |
|---|---|
| `Ctrl+Alt+V` | Mở thẳng lịch sử clipboard |
| `Enter` | Dán vào ứng dụng bạn đang dùng |
| `Ctrl+Enter` | Chỉ copy, không dán |
| `Ctrl+T` | Lọc theo loại: chữ, ảnh, liên kết, file |
| `Ctrl+K` | Ghim, lưu thành ghi chú, mở liên kết, xoá |

- Muốn tạm ngừng lưu (ví dụ khi copy mật khẩu): gõ `tạm dừng ghi` (hoặc `pause clipboard`) rồi `Enter`. Nội dung mà trình quản lý mật khẩu đánh dấu riêng tư thì không bao giờ được lưu.
- Thời gian giữ và số mục tối đa: **Cài đặt › Clipboard**.

## 4. Tính toán và đổi đơn vị

Gõ thẳng phép tính, kết quả hiện ngay. `Enter` để copy kết quả.

```
(120+80)*3          2^64-1            15% của 2tr       200 + 10%
100 usd to vnd      500k vnd to usd   5ft 11in to cm    100 c to f
2 chỉ to g          3 sào to m2       1 GiB to MB       255 to hex
```

Tỷ giá lấy từ open.er-api.com, chỉ khi bạn gõ phép đổi tiền, tối đa mỗi ngày một lần. Kiểu số `1.234,5` hay `1,234.5` chọn ở **Cài đặt › Chung**.

## 5. Ngày giờ và âm lịch

```
hôm nay             ngày mai            20/1 âm             tết
trung thu           giỗ tổ              còn bao nhiêu ngày đến tết
từ 1/1/2026 đến 30/4/2026               30 ngày nữa         100 ngày trước
in 2 weeks          2026-02-17 + 1 tháng
giờ tokyo           london 14:00        9h sáng ở new york
```

- Ngày dương luôn kèm ngày âm, năm can chi và thứ trong tuần.
- Ngày đầy đủ cần năm 4 chữ số (`30/4/2026`); `15/8` đứng một mình được hiểu là phép chia.
- Giờ các thành phố có tính giờ mùa hè (Mỹ, châu Âu, Úc, New Zealand).

### Lịch âm

Gõ `lịch âm` (hoặc `lịch tháng`) rồi `Enter` để mở lịch tháng: mỗi ô có ngày dương và ngày âm. Mùng 1 và rằm được tô màu, ngày lễ có chấm nhỏ.

- Bấm một ngày để xem chi tiết ở bên phải: can chi, tiết khí, ngày lễ và các ngày lễ sắp tới (bấm vào để nhảy tới). Mọi thông tin theo loại lịch đang chọn.
- Chuyển tháng bằng nút `‹` `›`, lăn chuột hoặc `PgUp` `PgDn`; chuyển ngày bằng phím mũi tên. Nút **Hôm nay** hoặc `Home` để quay về.
- Gõ ngày để nhảy tới: `25/12`, `15/8 âm`, `tháng 8`. Ở đây không cần ghi năm. Gõ tên ngày lễ để tìm: `trung thu`, `thất tịch`…
- `Enter` copy ngày âm của ngày đang chọn (gõ ngày âm thì copy ngày dương), `Ctrl+K` xem thao tác khác.
- **Chọn loại lịch**: Việt Nam, Trung Quốc, Hàn Quốc, Nhật Bản. Đổi bằng `Ctrl+T` ngay trong lịch, gõ `lịch trung quốc` ở ô tìm kiếm, hoặc **Cài đặt › Chung › Lịch âm**.

Loại lịch đã chọn dùng cho mọi câu hỏi ngày âm trong Vụt, kể cả ở phần trên. Các nước tính theo múi giờ riêng nên có năm lệch nhau: Tết 2030 ở Việt Nam là 2/2, ở Trung Quốc là 3/2. Tên con giáp cũng theo từng nước (Mão là Mèo ở Việt Nam, Thỏ ở nơi khác). Giỗ Tổ Hùng Vương luôn tính theo lịch Việt Nam.

> Nhật Bản không còn dùng âm lịch chính thức; Vụt tính theo lịch cũ. Ngày của Trung Quốc trước 1929 và Hàn Quốc trước 1912 có thể lệch một ngày.

## 6. Tìm file

- Ở nhóm **Tất cả**, gõ từ 3 chữ trở lên: vài file khớp nhất hiện dưới phần ứng dụng.
- Nhấn `Tab` tới nhóm **Tệp** để tìm riêng file. Khi chưa gõ gì, nhóm này hiện các file mở hoặc sửa gần đây.
- Tìm theo tên trong Desktop, Documents, Downloads, Pictures, Videos, Music và các file mở gần đây. Bỏ qua `node_modules`, `.git`, file ẩn và file hệ thống.

| Phím | Việc |
|---|---|
| `Enter` | Mở file hoặc thư mục |
| `Ctrl+Enter` | Hiện trong Explorer |
| `Ctrl+C` | Copy chính file, dán được vào Explorer hay khung chat |
| `Ctrl+Shift+C` | Copy đường dẫn đầy đủ |
| `Ctrl+Shift+V` | Dán đường dẫn vào ứng dụng đang dùng |

Thêm thư mục khác, bỏ thư mục đã thêm, hay lập lại chỉ mục: **Cài đặt › Tệp**. Lần đầu lập chỉ mục mất vài giây, sau đó app tự quét lại ở nền.

**Tìm trên cả máy.** Vụt dùng được chỉ mục của Arke, goz hoặc Everything: vào **Cài đặt › Tệp › Tìm toàn máy** để chọn. Phần mềm chưa có trên máy được ghi *(chưa cài)*; Vụt không cài hộ, bạn cài và mở nó lên là dùng được. Khi phần mềm đã chọn đang chạy, nhóm **Tệp** có thêm phần **Toàn máy** bên dưới, gồm file ở mọi nơi, và hiểu cả bộ lọc như `report ext:pdf` hay `size:>10mb`.

- **Arke** tự đưa file khớp nhất lên đầu, nhưng không khớp hết chữ gõ không dấu (`huong dan` không ra *Hướng dẫn*), nên hãy gõ đủ dấu.
- **goz** và **Everything** tìm được cả khi gõ không dấu. Từ khoá khớp hơn 1.000 file thì chỉ xét những file mới sửa nhất; không thấy file cũ thì gõ thêm chữ.

## 7. Emoji và ký tự đặc biệt

Gõ `:` rồi từ khoá, tiếng Việt hay tiếng Anh đều được:

```
:cười   :tim   :smile   :lửa   :ok
:mũi tên   :đồng   :euro   :vô cực   :ngoặc
```

`Enter` dán vào ứng dụng đang dùng, `Ctrl+Enter` chỉ copy. Gõ `emoji` để mở danh sách.

## 8. Ghi chú

| Phím | Việc |
|---|---|
| `Ctrl+Alt+N` | Mở / đóng ghi chú gần nhất |
| Gõ `ghi chú` › **Tất cả ghi chú** | Mở danh sách ghi chú (cũng có ở nhóm **Ghi chú**, hoặc chuột phải biểu tượng ở khay) |
| Trong danh sách: `Enter` | Sửa ghi chú đang chọn. `Ctrl+P` ghim, `Ctrl+Del` xoá vào Thùng rác |
| Nhóm **Ghi chú** | Tìm ghi chú, hoặc gõ tiêu đề rồi `Enter` để tạo mới |
| `Ctrl+N` | (trong ghi chú) Ghi chú mới |
| `Ctrl+P`, nút **Tất cả ghi chú** | (trong ghi chú) Danh sách ghi chú |
| `Ctrl+T` | (trong ghi chú) Luôn nổi trên cùng |
| `Ctrl+Enter` | (trong ghi chú) Thêm việc cần làm |
| `Esc` | Đóng, tự lưu |

Ghi chú là file `.md` thường trong `Documents\Vut Notes`, mở được bằng bất kỳ trình soạn thảo nào.

## 9. Giao diện

Có 7 bộ màu: **Theo Windows, Mực, Sáng, Kính lỏng, Đêm xanh, Hoa đào, Cà phê**. Đổi trong **Cài đặt › Giao diện**, hoặc gõ tên bộ màu ở ô tìm kiếm (`kính`, `hoa đào`…).

Với **Kính lỏng**:
- **Độ phủ màu kính**: *Trong* thấy rõ nền phía sau nhất, *Mờ* dễ đọc chữ nhất.
- **Kiểu làm mờ** (chỉ áp dụng cho cửa sổ tìm kiếm): *Mờ nhẹ* trong nhất và là lựa chọn của *Tự động*; *Windows 11* và *Acrylic* đục hơn nhưng chữ dễ đọc hơn. Cửa sổ Cài đặt luôn dùng kiểu Windows 11 và sẽ đục khi bạn chuyển sang cửa sổ khác. Cửa sổ Ghi chú luôn dùng nền đặc.
- Cần bật **Settings › Personalization › Colors › Transparency effects** của Windows. Chế độ tiết kiệm pin cũng có thể tắt hiệu ứng trong suốt.

## 10. Cửa sổ Cài đặt

Mở bằng `Ctrl+,`, nút Cài đặt ở góc dưới bên trái cửa sổ tìm kiếm, hoặc chuột phải biểu tượng ở khay hệ thống › Cài đặt.

| Mục | Có gì |
|---|---|
| Chung | Chạy cùng Windows, ngôn ngữ, kiểu số, loại lịch âm |
| Giao diện | Bộ màu, độ phủ và kiểu làm mờ của kính |
| Phím tắt | Đổi phím mở Vụt, clipboard, ghi chú (bấm vào phím rồi nhấn tổ hợp mới) |
| Tiện ích | Bật/tắt từng tính năng: máy tính, lịch âm, text đang chọn, đổi định dạng cho Teams, emoji, ứng dụng, tệp, ghi chú, clipboard, lệnh hệ thống, gỡ ứng dụng, tìm web |
| Alias | Xem, đổi (`Enter`), xoá (`Del`) các alias đã đặt |
| Quản lý cửa sổ | Phím tắt cho từng lệnh, bộ phím có sẵn, bấm lặp, khoảng hở, cỡ tự đặt |
| Clipboard | Bật/tắt ghi, thời gian giữ, số mục tối đa |
| Tệp | Hiện file trong kết quả, chọn phần mềm tìm toàn máy, lập lại chỉ mục, thêm/bỏ thư mục |
| Dữ liệu | Mở thư mục ghi chú, thư mục dữ liệu và `config.ini` |
| Hướng dẫn sử dụng | Bản tóm tắt của tài liệu này |
| Thông tin | Phiên bản, bộ nhớ đang dùng |

Trong cửa sổ Cài đặt: `↑` `↓` chọn dòng, `←` `→` đổi giá trị, `Enter`/`Space` bật tắt, `Ctrl+Tab` hoặc `PageUp`/`PageDown` đổi mục, `Esc` đóng.

Tắt một tiện ích thì kết quả, nhóm và phím tắt của nó biến mất, phần chạy nền (lập chỉ mục tệp, ghi clipboard) cũng dừng. Dữ liệu đã lưu vẫn còn, bật lại là dùng tiếp. Mở nhanh mục này: gõ `tiện ích` hoặc `extensions`.

## 11. Dữ liệu được lưu ở đâu

| Thứ | Chỗ |
|---|---|
| Cài đặt | `%LOCALAPPDATA%\Vut\config.ini` |
| Alias | `%LOCALAPPDATA%\Vut\aliases.tsv` |
| Lịch sử clipboard (mã hoá) | `%LOCALAPPDATA%\Vut\clipboard` |
| Ghi chú | `Documents\Vut Notes` (đổi bằng `notes_dir=` trong `config.ini`) |
| Chương trình | `%LOCALAPPDATA%\Programs\Vut\vut.exe` |

Kết nối mạng duy nhất là lấy tỷ giá khi bạn đổi tiền.

## 12. Gặp vấn đề

| Hiện tượng | Cách xử lý |
|---|---|
| Nhấn `Alt+Space` không có gì | App khác đang giữ phím: thử `Ctrl+Alt+Space`, hoặc đổi phím trong Cài đặt › Phím tắt (dòng đó sẽ báo *Ứng dụng khác đang giữ phím này*) |
| Không thấy file vừa tạo | Cài đặt › Tệp › **Lập lại**, hoặc kiểm tra thư mục đó đã nằm trong danh sách chưa |
| Phím tắt cửa sổ không chạy | Mở Cài đặt › Quản lý cửa sổ: dòng báo *Ứng dụng khác đang giữ phím này* thì chọn phím khác. Không báo gì thì có thể ứng dụng đang chạy quyền Administrator |
| Kính trông đục | Chọn *Kiểu làm mờ* là *Mờ nhẹ*, chỉnh *Độ phủ màu kính* sang *Trong*, kiểm tra Transparency effects của Windows |
| Clipboard không ghi | Gõ `tiếp tục ghi` (hoặc `resume clipboard`), hoặc bật lại ở Cài đặt › Clipboard |
| Thiếu một nhóm hoặc phím tắt không chạy | Xem tính năng đó có đang tắt ở Cài đặt › Tiện ích không |
| Muốn thoát hẳn | Gõ `quit` trong ô tìm kiếm, hoặc chuột phải biểu tượng ở khay › Thoát |
