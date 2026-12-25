//! API extension nội bộ. Thêm extension mới: viết một struct `impl Extension`,
//! rồi thêm một dòng vào `ADDONS`. Xem `system.rs` làm ví dụ ngắn nhất.
pub mod apps;
pub mod arrange;
pub mod calculator;
pub mod clipboard;
pub mod emoji;
pub mod files;
pub mod lunar;
pub mod notes;
pub mod selection;
pub mod settings;
pub mod system;
pub mod teams;
pub mod uninstall;
pub mod web;

use crate::{ui::{icons::Glyph, theme::Hue}, win::{clip::Clip, shell::App}};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};
pub use vut_core::i18n::{every, mark, tf, tn, tr};
use vut_core::{alias::Aliases, config::{write_atomic, Config}, rates::Rates, search, store::Store};

pub struct Query<'a> {
    pub raw: &'a str,
    pub folded: String,
    /// Khớp mọi nhãn, để lấy đủ các lệnh của một extension.
    pub any: bool,
}
impl<'a> Query<'a> {
    pub fn new(raw: &'a str) -> Query<'a> {
        Query { raw, folded: search::fold(raw), any: false }
    }
    pub fn any() -> Query<'static> {
        Query { any: true, ..Query::new("") }
    }
    pub fn empty(&self) -> bool {
        !self.any && self.folded.trim().is_empty()
    }
    /// Điểm cao nhất trên mọi ngôn ngữ của một nhãn.
    pub fn both(&self, en: &'static str) -> Option<i32> {
        every(en).filter_map(|s| self.score(s)).max()
    }
    pub fn score(&self, text: &str) -> Option<i32> {
        if self.any {
            return Some(0);
        }
        search::score(&self.folded, &search::fold(text))
    }
}

#[derive(Clone, PartialEq)]
pub enum Icon {
    Glyph(Glyph, Hue),
    /// Icon do Windows cung cấp cho đường dẫn/AUMID này.
    Shell(String),
    Color(u32),
    /// Một ký tự hoặc emoji, vẽ to ở giữa ô.
    Text(String),
    /// Màn hình thu nhỏ, tô phần x0, y0, x1, y1 (0 tới 1).
    Area([f32; 4], Hue),
}

/// Kết quả nổi bật, vẽ thành thẻ lớn.
#[derive(Clone)]
pub struct Hero {
    pub expr: String,
    pub result: String,
    pub note: String,
}

#[derive(Clone)]
pub struct Item {
    pub key: String,
    pub icon: Icon,
    pub title: String,
    pub sub: String,
    pub tag: String,
    pub section: &'static str,
    pub score: i32,
    pub pinned: bool,
    /// Alias người dùng đặt, hiện cạnh tên.
    pub alias: String,
    pub hero: Option<Hero>,
    /// Hành động đầu là Enter, thứ hai là Ctrl+Enter. Tạo lười vì danh sách có thể dài.
    pub actions: Rc<dyn Fn() -> Vec<Action>>,
}
impl Item {
    pub fn new(key: impl Into<String>, icon: Icon, title: impl Into<String>, actions: impl Fn() -> Vec<Action> + 'static) -> Item {
        Item { key: key.into(), icon, title: title.into(), sub: String::new(), tag: String::new(), section: "", score: 0, pinned: false, alias: String::new(), hero: None, actions: Rc::new(actions) }
    }
    pub fn sub(mut self, s: impl Into<String>) -> Item { self.sub = s.into(); self }
    pub fn tag(mut self, s: impl Into<String>) -> Item { self.tag = s.into(); self }
    pub fn section(mut self, s: &'static str) -> Item { self.section = s; self }
    pub fn score(mut self, s: i32) -> Item { self.score = s; self }
    /// Gán alias được không: chỉ những thứ còn nguyên ở lần tìm sau, dựng lại được bằng `Extension::find`.
    pub fn aliasable(&self) -> bool {
        match self.key.as_str() {
            "note:from-query" => false,
            // "Tạo ghi chú “…”" dùng chung khoá này nhưng chỉ sống theo từ khoá
            "cmd:note-new" => self.title == tr("New note"),
            k => ["app:", "sys:", "cmd:", "file:", "note:"].iter().any(|p| k.starts_with(p)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key { pub ctrl: bool, pub shift: bool, pub vk: u16 }
pub const fn ctrl(c: char) -> Key { Key { ctrl: true, shift: false, vk: c as u16 } }
pub const fn ctrl_shift(c: char) -> Key { Key { ctrl: true, shift: true, vk: c as u16 } }
pub const CTRL_DEL: Key = Key { ctrl: true, shift: false, vk: 0x2E };

#[derive(Clone)]
pub struct Action {
    pub label: String,
    pub key: Option<Key>,
    pub danger: bool,
    pub run: Rc<dyn Fn(&mut Cx)>,
}
pub fn act(label: impl Into<String>, run: impl Fn(&mut Cx) + 'static) -> Action {
    Action { label: label.into(), key: None, danger: false, run: Rc::new(run) }
}
impl Action {
    pub fn key(mut self, k: Key) -> Action { self.key = Some(k); self }
    pub fn danger(mut self) -> Action { self.danger = true; self }
}

pub enum Op {
    Hide,
    Copy(Clip),
    Paste(Clip),
    Refresh,
    Tab(Tab),
    Query(String),
    /// Nhập alias cho kết quả có khoá này.
    Alias(String),
    Toast(String),
    /// Hỏi lại trước khi làm: tiêu đề, nhãn nút, việc cần làm.
    Confirm(String, String, Rc<dyn Fn(&mut Cx)>),
    /// None = ghi chú mới với nội dung ban đầu.
    Note(Option<PathBuf>, String),

    Reconfigure,
    FetchRates,
    /// Vừa gỡ ứng dụng: quét lại danh sách ứng dụng ở những lần mở sắp tới.
    RescanApps,
    /// Mở cửa sổ Cài đặt.
    Settings,
    /// Mở cửa sổ Cài đặt ở mục Hướng dẫn
    Guide,
    /// Mở cửa sổ Cài đặt ở mục Tiện ích
    Extensions,
    /// Mở cửa sổ Cài đặt ở mục Alias
    Aliases,
    /// Dời cửa sổ vừa dùng, theo mã lệnh của `arrange`.
    Window(String),
    /// Mở cửa sổ Cài đặt ở mục Quản lý cửa sổ
    Windows,
    Quit,
}
/// Action không tự đụng vào cửa sổ, chỉ xếp hàng việc cần làm.
#[derive(Default)]
pub struct Cx {
    pub ops: Vec<Op>,
}
impl Cx {
    pub fn op(&mut self, o: Op) -> &mut Cx { self.ops.push(o); self }
    pub fn hide(&mut self) -> &mut Cx { self.op(Op::Hide) }
    pub fn toast(&mut self, s: impl Into<String>) -> &mut Cx { self.op(Op::Toast(s.into())) }
    pub fn copy(&mut self, s: impl Into<String>) -> &mut Cx { self.op(Op::Copy(Clip::Text(s.into()))) }
    pub fn refresh(&mut self) -> &mut Cx { self.op(Op::Refresh) }
}

pub enum Preview {
    Text(String),
    /// Chữ đơn cách
    Code(String),
    Blob(u64),
    Color(u32),
}
pub struct Detail {
    pub preview: Preview,
    pub meta: Vec<(&'static str, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab { All, Clip, Calc, Notes, Settings, Files, Uninstall, Lunar }
/// Các nhóm trên thanh nhóm. `Settings`, `Uninstall` và `Lunar` chỉ mở bằng lệnh.
pub const TABS: [(Tab, &str, Glyph); 5] = [
    (Tab::All, mark("All"), Glyph::All),
    (Tab::Clip, mark("Clipboard"), Glyph::Clip),
    (Tab::Calc, mark("Calculate"), Glyph::Calc),
    (Tab::Notes, mark("Notes"), Glyph::Note),
    (Tab::Files, mark("Files"), Glyph::File),
];

/// Lịch tháng dạng lưới, vẽ bởi `ui::month`.
pub struct Month {
    pub title: String,
    pub sub: String,
    /// 42 ô, bắt đầu từ thứ Hai.
    pub days: Vec<DayCell>,
    pub info: DayInfo,
}
pub struct DayCell {
    pub j: i64,
    pub sun: u32,
    /// Ngày âm; mùng 1 ghi cả tháng.
    pub moon: String,
    /// Thuộc tháng đang xem.
    pub inside: bool,
    pub today: bool,
    pub sel: bool,
    pub sunday: bool,
    /// Mùng 1 hoặc rằm
    pub strong: bool,
    pub holiday: bool,
}
/// Chi tiết của ngày đang chọn.
pub struct DayInfo {
    pub date: String,
    pub moon: String,
    pub lines: Vec<String>,
    pub holidays: Vec<&'static str>,
    /// (ngày, tên, còn bao lâu)
    pub next: Vec<(i64, String, String)>,
}
/// Chuyển ngày trong lịch tháng.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go { Day(i64), Days(i64), Months(i64), Today }

pub trait Extension {
    /// Kết quả góp vào tab "Tất cả".
    fn root(&mut self, _q: &Query) -> Vec<Item> { vec![] }
    /// Dựng lại một kết quả theo khoá, dù từ khoá không khớp. Mặc định: tìm trong các lệnh của `root`.
    fn find(&mut self, key: &str) -> Option<Item> {
        if !key.starts_with("cmd:") && !key.starts_with("sys:") {
            return None;
        }
        self.root(&Query::any()).into_iter().find(|i| i.key == key)
    }
    /// Tab riêng, nếu có.
    fn tab(&self) -> Option<Tab> { None }
    fn placeholder(&self) -> &'static str { "" }
    fn list(&mut self, _q: &Query) -> Vec<Item> { vec![] }
    /// Có cột xem trước bên phải không.
    fn split(&self) -> bool { false }
    fn detail(&mut self, _key: &str) -> Option<Detail> { None }
    fn empty(&self) -> (&'static str, &'static str) { (tr("No results"), tr("Try another search")) }
    /// Bộ lọc phụ, đổi bằng Ctrl+T.
    fn filter(&self) -> Option<&'static str> { None }
    fn next_filter(&mut self) {}
    /// Đang xem lịch tháng thì vẽ lưới này thay cho danh sách; `list` khi đó trả về đúng một mục là ngày đang chọn.
    fn month(&mut self) -> Option<Month> { None }
    fn go(&mut self, _to: Go) {}
    /// Cửa sổ vừa ẩn: thả dữ liệu tạm.
    fn on_hide(&mut self) {}
}

pub struct Shared {
    pub data: PathBuf,
    pub config: RefCell<Config>,
    pub store: RefCell<Store>,
    pub rates: RefCell<Rates>,
    pub rates_busy: std::cell::Cell<bool>,
    pub apps: RefCell<Vec<App>>,
    pub files: RefCell<Vec<vut_core::files::Entry>>,
    /// Kết quả tìm toàn máy của phần mềm đang chọn.
    pub whole: RefCell<vut_core::engine::Remote>,
    /// Ứng dụng gỡ được; None = chưa quét xong. Chỉ có khi đang mở danh sách.
    pub installed: RefCell<Option<Vec<vut_core::uninstall::Entry>>>,
    pub usage: RefCell<Usage>,
    pub aliases: RefCell<Aliases>,
    /// Text đang bôi đen ở ứng dụng khác lúc mở Vụt.
    pub selection: RefCell<Option<String>>,
    /// Hotkey đăng ký thất bại (app khác đang giữ).
    pub hotkey_fail: RefCell<Vec<String>>,
}
pub type Sh = Rc<Shared>;

impl Shared {
    pub fn notes_dir(&self) -> PathBuf {
        match self.config.borrow().get("notes_dir", "") {
            "" => crate::win::shell::folder(&windows::Win32::UI::Shell::FOLDERID_Documents).unwrap_or(self.data.clone()).join("Vut Notes"),
            d => PathBuf::from(d),
        }
    }
    /// Tiện ích có đang bật không. `key`: `Addon.key`.
    pub fn on(&self, key: &str) -> bool {
        self.config.borrow().flag(key, true)
    }
    /// Ứng dụng mà Vụt không đọc clipboard của nó.
    pub fn clip_ignored(&self) -> Vec<String> {
        self.config.borrow().get("clip_ignore", "KeePass.exe,KeePassXC.exe").split(',').map(|s| s.trim().to_string()).collect()
    }
    pub fn tab_on(&self, t: Tab) -> bool {
        ADDONS.iter().find(|a| a.tab == Some(t)).is_none_or(|a| self.on(a.key))
    }
    /// Các tab đang dùng được, theo thứ tự hiển thị.
    pub fn tabs(&self) -> Vec<(Tab, &'static str, Glyph)> {
        TABS.into_iter().filter(|t| self.tab_on(t.0)).collect()
    }
    pub fn comma(&self) -> bool {
        self.config.borrow().get("number", number_default()) == "vi"
    }
}

pub fn number_default() -> &'static str {
    if vut_core::i18n::code() == "vi" { "vi" } else { "en" }
}

/// Một extension bật tắt được ở Cài đặt › Tiện ích.
pub struct Addon {
    /// Khoá trong config.ini: `0` = tắt, không có = bật.
    pub key: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    pub glyph: Glyph,
    pub hue: Hue,
    /// Tab ẩn theo khi tắt.
    pub tab: Option<Tab>,
    make: fn(Sh) -> Box<dyn Extension>,
}
pub const APPS: &str = "ext_apps";
pub const FILES: &str = "ext_files";
pub const CLIP: &str = "ext_clipboard";
pub const NOTES: &str = "ext_notes";
pub const WEB: &str = "ext_web";
pub const SELECTION: &str = "selection";
pub const WINDOWS: &str = "ext_windows";
pub const LUNAR: &str = "ext_lunar";

pub const ADDONS: [Addon; 13] = [
    Addon { key: "ext_calculator", name: mark("Calculator"), sub: mark("Math, units, currency, dates and time zones"), glyph: Glyph::Calc, hue: Hue::Nghe, tab: Some(Tab::Calc), make: |sh| Box::new(calculator::Calculator::new(sh)) },
    Addon { key: LUNAR, name: mark("Lunar calendar"), sub: mark("Vietnamese, Chinese, Korean and Japanese lunar dates and festivals"), glyph: Glyph::Moon, hue: Hue::Tim, tab: Some(Tab::Lunar), make: |sh| Box::new(lunar::Lunar::new(sh)) },
    Addon { key: SELECTION, name: mark("Selected text"), sub: mark("Offers actions for text you selected before opening Vụt"), glyph: Glyph::Swap, hue: Hue::Tim, tab: None, make: |sh| Box::new(selection::Selection(sh)) },
    Addon { key: "ext_teams", name: mark("Convert for Teams"), sub: mark("Turns selected or copied text into tables, lists and headings to paste into Teams"), glyph: Glyph::Text, hue: Hue::Tim, tab: None, make: |sh| Box::new(teams::Teams::new(sh)) },
    Addon { key: "ext_emoji", name: mark("Emoji & symbols"), sub: mark("Type : then a word, like :smile or :arrow"), glyph: Glyph::Palette, hue: Hue::San, tab: None, make: |_| Box::new(emoji::Emoji) },
    Addon { key: APPS, name: mark("Applications"), sub: mark("Find and open installed apps"), glyph: Glyph::App, hue: Hue::Bien, tab: None, make: |sh| Box::new(apps::Apps(sh)) },
    Addon { key: FILES, name: mark("Files"), sub: mark("Search files by name; off also stops indexing"), glyph: Glyph::File, hue: Hue::Nghe, tab: Some(Tab::Files), make: |sh| Box::new(files::Files(sh)) },
    Addon { key: NOTES, name: mark("Notes"), sub: mark("Quick notes in a floating window"), glyph: Glyph::Note, hue: Hue::Tim, tab: Some(Tab::Notes), make: |sh| Box::new(notes::Notes::new(sh)) },
    Addon { key: CLIP, name: mark("Clipboard history"), sub: mark("Off also stops recording; saved history is kept"), glyph: Glyph::Clip, hue: Hue::Bien, tab: Some(Tab::Clip), make: |sh| Box::new(clipboard::Clipboard::new(sh)) },
    Addon { key: WINDOWS, name: mark("Window management"), sub: mark("Move and resize the window you're using, by name or shortcut"), glyph: Glyph::Window, hue: Hue::La, tab: None, make: |sh| Box::new(arrange::Arrange(sh)) },
    Addon { key: "ext_system", name: mark("System commands"), sub: mark("Lock, sleep, restart, shut down, empty the Recycle Bin"), glyph: Glyph::Power, hue: Hue::Da, tab: None, make: |sh| Box::new(system::System(sh)) },
    Addon { key: "ext_uninstall", name: mark("Uninstall apps"), sub: mark("Choose an installed app and run its uninstaller"), glyph: Glyph::Trash, hue: Hue::San, tab: Some(Tab::Uninstall), make: |sh| Box::new(uninstall::Uninstall(sh)) },
    Addon { key: WEB, name: mark("Web search"), sub: mark("Open a web address, or search the web for what you typed"), glyph: Glyph::Web, hue: Hue::Bien, tab: None, make: |sh| Box::new(web::Web(sh)) },
];

/// Các extension đang bật. Cài đặt luôn có, để còn đường bật lại.
pub fn registry(sh: &Sh) -> Vec<Box<dyn Extension>> {
    let mut v: Vec<Box<dyn Extension>> = ADDONS.iter().filter(|a| sh.on(a.key)).map(|a| (a.make)(sh.clone())).collect();
    v.push(Box::new(settings::Settings(sh.clone())));
    v
}

/// Đưa các kết quả có alias khớp từ khoá vào `v`, kể cả khi tên của chúng không khớp.
/// Đúng alias: trên mọi kết quả khác. Phần đầu alias: trên các kết quả khớp phần đầu tên.
pub fn apply_aliases(sh: &Sh, ext: &mut [Box<dyn Extension>], q: &Query, v: &mut Vec<Item>) {
    for (a, exact) in sh.aliases.borrow().hits(&q.folded) {
        let n = v.iter().position(|i| i.key == a.key).or_else(|| {
            v.push(ext.iter_mut().find_map(|e| e.find(&a.key))?);
            Some(v.len() - 1)
        });
        if let Some(i) = n.map(|n| &mut v[n]) {
            i.score = if exact { 10_000 } else { i.score.max(950) };
        }
    }
}

/// Số lần dùng và mục đã ghim, theo `Item.key`.
pub struct Usage {
    path: PathBuf,
    map: HashMap<String, (u32, i64, bool)>,
}
impl Usage {
    pub fn load(path: PathBuf) -> Usage {
        let map = std::fs::read_to_string(&path).unwrap_or_default().lines().filter_map(|l| {
            let mut p = l.splitn(4, '\t');
            let v = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()? == "1");
            Some((p.next()?.to_string(), v))
        }).collect();
        Usage { path, map }
    }
    pub fn get(&self, k: &str) -> (u32, i64, bool) {
        self.map.get(k).copied().unwrap_or_default()
    }
    pub fn hit(&mut self, k: &str) {
        let e = self.map.entry(k.into()).or_default();
        *e = (e.0 + 1, crate::win::now(), e.2);
        self.save();
    }
    pub fn toggle_pin(&mut self, k: &str) {
        let e = self.map.entry(k.into()).or_default();
        e.2 = !e.2;
        self.save();
    }
    fn save(&self) {
        let s: String = self.map.iter().map(|(k, v)| format!("{}\t{}\t{}\t{k}\n", v.0, v.1, v.2 as u8)).collect();
        let _ = write_atomic(&self.path, s.as_bytes());
    }
}

pub fn size_label(b: u64) -> String {
    match b {
        0..=1023 => format!("{b} B"),
        1024..=1048575 => format!("{:.1} KB", b as f64 / 1024.0),
        _ => format!("{:.1} MB", b as f64 / 1048576.0),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use vut_core::store::Vault;

    pub fn shared(name: &str) -> Sh {
        let data = std::env::temp_dir().join(format!("vut-ext-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        let config = Config::load(data.join("config.ini"));
        config_notes(Shared {
            usage: RefCell::new(Usage::load(data.join("usage.tsv"))),
            aliases: RefCell::new(Aliases::load(data.join("aliases.tsv"))),
            store: RefCell::new(Store::open(data.join("clipboard"), Vault::new(&[7; 32], crate::win::sys::random), 10, 0, 0)),
            config: RefCell::new(config),
            rates: RefCell::default(),
            rates_busy: Default::default(),
            apps: RefCell::default(),
            files: RefCell::default(),
            whole: RefCell::default(),
            installed: RefCell::default(),
            selection: RefCell::default(),
            hotkey_fail: RefCell::default(),
            data,
        })
    }
    /// Không đụng tới thư mục ghi chú thật.
    fn config_notes(s: Shared) -> Sh {
        let d = s.data.join("notes").to_string_lossy().into_owned();
        s.config.borrow_mut().set("notes_dir", &d);
        Rc::new(s)
    }
    fn root_keys(sh: &Sh, raw: &str) -> Vec<String> {
        let q = Query::new(raw);
        registry(sh).iter_mut().flat_map(|e| e.root(&q)).map(|i| i.key).collect()
    }

    #[test]
    fn addons_default_on_and_toggle_off() {
        let sh = shared("toggle");
        assert_eq!(registry(&sh).len(), ADDONS.len() + 1);
        assert_eq!(sh.tabs().len(), TABS.len());
        for a in &ADDONS {
            sh.config.borrow_mut().set(a.key, "0");
            assert_eq!(registry(&sh).len(), ADDONS.len(), "{}", a.key);
            if let Some(t) = a.tab {
                assert!(!sh.tabs().iter().any(|x| x.0 == t), "{}", a.key);
                assert!(!registry(&sh).iter().any(|e| e.tab() == Some(t)), "{}", a.key);
            }
            sh.config.borrow_mut().set(a.key, "1");
        }
        // Tắt hết vẫn còn tab Tất cả và lệnh mở Cài đặt để bật lại
        for a in &ADDONS {
            sh.config.borrow_mut().set(a.key, "0");
        }
        assert!(sh.tabs().iter().map(|t| t.0).eq([Tab::All]));
        assert!(root_keys(&sh, "extensions").contains(&"cmd:extensions".to_string()));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn note_list_is_reachable_from_all() {
        let sh = shared("notes");
        for q in ["", "notes", "all notes", "ghi chu", "danh sach ghi chu"] {
            assert!(root_keys(&sh, q).contains(&"cmd:notes".to_string()), "{q:?}");
        }
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn selection_hides_actions_of_disabled_addons() {
        let sh = shared("sel");
        *sh.selection.borrow_mut() = Some("hello world".into());
        assert!(root_keys(&sh, "").iter().any(|k| k == "sel:note"));
        sh.config.borrow_mut().set(NOTES, "0");
        sh.config.borrow_mut().set(WEB, "0");
        let k = root_keys(&sh, "");
        assert!(k.iter().any(|k| k == "sel:translate"));
        assert!(!k.iter().any(|k| k == "sel:note" || k == "sel:web"));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    /// Kết quả tab Tất cả sau khi áp alias, xếp theo điểm.
    fn ranked(sh: &Sh, raw: &str) -> Vec<Item> {
        let q = Query::new(raw);
        let mut ext = registry(sh);
        let mut v: Vec<Item> = ext.iter_mut().flat_map(|e| e.root(&q)).collect();
        apply_aliases(sh, &mut ext, &q, &mut v);
        v.sort_by(|a, b| b.score.cmp(&a.score));
        v
    }
    fn app(name: &str) -> App {
        App { name: name.into(), folded: search::fold(name), aumid: None, lnk: None }
    }
    #[test]
    fn alias_finds_items_the_query_does_not_match() {
        let sh = shared("alias");
        let file = sh.data.join("Báo cáo.txt");
        std::fs::write(&file, "x").unwrap();
        std::fs::create_dir_all(sh.notes_dir()).unwrap();
        let note = sh.notes_dir().join("n.md");
        std::fs::write(&note, "Mua sữa").unwrap();
        *sh.apps.borrow_mut() = vec![app("Google Chrome"), app("Zq Tool")];
        for (n, key) in ["app:google chrome", "sys:lock", "sys:pause", "cmd:settings", "cmd:extensions", "cmd:theme-glass", "cmd:notes", "cmd:note-new", "cmd:clip", "cmd:emoji",
            &format!("file:{}", file.display()), &format!("note:{}", note.display())].into_iter().enumerate() {
            let alias = format!("zq{n}x");
            sh.aliases.borrow_mut().set(key, key, &alias).unwrap();
            let v = ranked(&sh, &alias);
            assert_eq!(v[0].key, key);
            assert_eq!(v.iter().filter(|i| i.key == key).count(), 1, "{key}");
            assert!(v[0].aliasable(), "{key}");
            sh.aliases.borrow_mut().set(key, key, "").unwrap();
        }
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn exact_alias_beats_everything_and_prefix_beats_name_prefix() {
        let sh = shared("alias-rank");
        *sh.apps.borrow_mut() = vec![app("Google Chrome"), app("Zq"), app("Zqa")];
        // Trùng với phép tính, địa chỉ web, emoji và tên ứng dụng
        for alias in ["2+2", "github.com", ":tim", "zq"] {
            sh.aliases.borrow_mut().set("app:google chrome", "Google Chrome", alias).unwrap();
            assert_eq!(ranked(&sh, alias)[0].key, "app:google chrome", "{alias}");
        }
        sh.aliases.borrow_mut().set("app:google chrome", "Google Chrome", "zqab").unwrap();
        assert_eq!(ranked(&sh, "zq").iter().take(3).map(|i| i.key.as_str()).collect::<Vec<_>>(), ["app:zq", "app:google chrome", "app:zqa"]);
        // Không gõ gì thì alias không chen vào
        assert!(!ranked(&sh, "").iter().any(|i| i.score >= 900));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn alias_of_missing_or_disabled_item_is_ignored() {
        let sh = shared("alias-off");
        *sh.apps.borrow_mut() = vec![app("Google Chrome")];
        sh.aliases.borrow_mut().set("app:google chrome", "Google Chrome", "zqx").unwrap();
        sh.aliases.borrow_mut().set("file:C:\\khong-co\\a.txt", "a.txt", "zqy").unwrap();
        assert!(!ranked(&sh, "zqy").iter().any(|i| i.key.starts_with("file:")));
        sh.config.borrow_mut().set(APPS, "0");
        assert!(!ranked(&sh, "zqx").iter().any(|i| i.key.starts_with("app:")));
        assert_eq!(sh.aliases.borrow().get("app:google chrome"), Some("zqx"));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn only_lasting_items_take_an_alias() {
        let sh = shared("alias-kind");
        let keys = |raw: &str| ranked(&sh, raw).into_iter().filter(Item::aliasable).map(|i| i.key).collect::<Vec<_>>();
        assert!(keys("2+2").iter().all(|k| k.starts_with("sys:") || k.starts_with("cmd:")), "{:?}", keys("2+2"));
        assert!(!keys("mua sua").contains(&"note:from-query".to_string()));
        assert!(!keys(":tim").iter().any(|k| k.starts_with("emoji:")));
        // Dòng "Tạo ghi chú “…”" ở tab Ghi chú chỉ sống theo từ khoá
        let mut n = notes::Notes::new(sh.clone());
        assert!(!n.list(&Query::new("mua sua")).iter().any(|i| i.key == "cmd:note-new" && i.aliasable()));
        assert!(n.list(&Query::new("")).iter().any(|i| i.key == "cmd:note-new" && i.aliasable()));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
}
