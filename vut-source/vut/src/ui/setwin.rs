//! Cửa sổ Cài đặt: cửa sổ riêng có thanh tiêu đề, danh mục bên trái, điều khiển bên phải.
//! Dùng chuột hoặc bàn phím: ↑↓ chọn dòng, ←→ đổi giá trị, Enter/Space bật tắt,
//! Ctrl+Tab hoặc PageUp/PageDown đổi mục, Esc đóng.
use super::{
    app::{self, blur_mode, current, dress, glass_alpha},
    icons::Glyph,
    paint::{Al, Font, Painter, R},
    theme::*,
};
use crate::{
    ext::{self, arrange, number_default, settings::{hotkey_on, HOTKEYS}, Op, Sh, ADDONS},
    win::{self, shell, sys, w},
};
use std::{cell::RefCell, path::PathBuf};
use vut_core::{engine::{Engine, State}, i18n::{self, mark, tf, tn, tr}, layout::{self, Dim}, lunar};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const W: f32 = 840.0;
const H: f32 = 600.0;
const SIDE: f32 = 214.0;
const ROW: f32 = 66.0;
const TOP: f32 = 82.0;
const FOOT: f32 = 40.0;
const CARD_H: f32 = 108.0;
const T_MSG: usize = 1;

const SECTIONS: [(&str, Glyph); 11] = [
    (mark("General"), Glyph::Gear),
    (mark("Appearance"), Glyph::Palette),
    (mark("Shortcuts"), Glyph::Key),
    (mark("Extensions"), Glyph::All),
    (mark("Aliases"), Glyph::Text),
    (mark("Window management"), Glyph::Window),
    (mark("Clipboard"), Glyph::Clip),
    (mark("Files"), Glyph::File),
    (mark("Data"), Glyph::Folder),
    (mark("User guide"), Glyph::Note),
    (mark("About"), Glyph::Info),
];
/// Chỉ số mục Hướng dẫn trong SECTIONS.
pub const GUIDE: usize = 9;
/// Chỉ số mục Tiện ích trong SECTIONS.
pub const EXTENSIONS: usize = 3;
/// Chỉ số mục Alias trong SECTIONS.
pub const ALIASES: usize = 4;
/// Chỉ số mục Quản lý cửa sổ trong SECTIONS.
pub const WINDOWS: usize = 5;

/// Hướng dẫn: (nhóm, [(phím hoặc ví dụ, giải thích)]). Ví dụ là chữ trơn, trừ khi bọc mark().
const GUIDE_ROWS: &[(&str, &[(&str, &str)])] = &[
    (mark("Basics"), &[
        ("Alt+Space", mark("Open or hide Vụt from any app")),
        (mark("Just type"), mark("Apps, files, notes, settings and answers appear as you type")),
        ("↑ ↓   Enter", mark("Choose a result and run it")),
        ("Ctrl+Enter", mark("Run the second action, like Copy instead of Paste")),
        ("Ctrl+K", mark("Show every action for the selected result")),
        ("Ctrl+Shift+A", mark("Give the selected result an alias, a short name of your own")),
        ("Ctrl+1 … 9", mark("Run result number 1 to 9 right away")),
        ("Tab   Shift+Tab", mark("Switch group: All, Clipboard, Calculate, Notes, Files")),
        ("Ctrl+Backspace", mark("Delete the last word")),
        ("Esc", mark("Hide Vụt and go back to your app")),
    ]),
    (mark("Selected text"), &[
        ("Alt+Space", mark("Select text in any app first, then translate, search or save it as a note")),
        ("Enter   Ctrl+Enter", mark("Translate, or translate the other way (Vietnamese ⇄ English)")),
        ("teams", mark("Turn selected or copied text into tables and lists, then press Ctrl+V in Teams")),
    ]),
    (mark("Window management"), &[
        (mark("left half    maximize"), mark("Move or resize the window you were just using")),
        (mark("restore window"), mark("Put it back where it was before Vụt moved it")),
        (mark("Window management"), mark("Set shortcuts, gaps, repeat presses and your own sizes")),
    ]),
    (mark("Clipboard"), &[
        ("Ctrl+Alt+V", mark("Open clipboard history directly")),
        ("Enter   Ctrl+Enter", mark("Paste into the app you were using, or only copy")),
        ("Ctrl+T", mark("Filter by type: text, images, links, files")),
        ("Ctrl+K", mark("Pin, save as note, open the link or delete an item")),
        (mark("Pause clipboard recording"), mark("Type this command to stop saving for a while")),
    ]),
    (mark("Calculate"), &[
        ("(120+80)*3    2^64-1", mark("Math, answered while you type")),
        ("15% của 2tr    200 + 10%", mark("Percentages, and amounts like 500k or 2tr")),
        ("100 usd to vnd", mark("Currency, refreshed at most once a day")),
        ("5ft 11in to cm    2 chỉ to g", mark("Units, including Vietnamese ones like chỉ and sào")),
        ("255 to hex", mark("Number bases")),
    ]),
    (mark("Dates and time"), &[
        ("20/1 âm    tết    trung thu", mark("Lunar dates and holidays, with the solar date")),
        (mark("lunar calendar    lunar korea"), mark("Month calendar with lunar dates; Ctrl+T switches the country")),
        ("còn bao nhiêu ngày đến tết", mark("Countdown to a date or a holiday")),
        ("từ 1/1/2026 đến 30/4/2026", mark("Days between two dates")),
        ("30 ngày nữa    in 2 weeks", mark("Count days forward or back")),
        ("giờ tokyo    london 14:00", mark("Time in other cities, daylight saving included")),
    ]),
    (mark("Files"), &[
        (mark("3 letters or more"), mark("The best matching files show under apps in All")),
        (mark("Files group"), mark("Search by name in your user folders, recent files first")),
        ("Ctrl+C", mark("Copy the file itself, ready to paste in Explorer or a chat")),
        ("Ctrl+Shift+C", mark("Copy the full path")),
        ("Ctrl+Shift+V", mark("Paste the path into the app you were using")),
    ]),
    (mark("Emoji & symbols"), &[
        (":cười    :tim    :smile", mark("Emoji by name, in Vietnamese or English")),
        (":mũi tên    :euro    :đồng", mark("Symbols: arrows, math, currency, quotes")),
    ]),
    (mark("Notes"), &[
        ("Ctrl+Alt+N", mark("Open or close your latest note")),
        (mark("All notes"), mark("Type this command to see every note; Enter edits the selected one")),
        (mark("Notes group"), mark("Search notes, or type a title and press Enter to create one")),
        ("Ctrl+N    Ctrl+P", mark("In a note: new note, list of notes")),
        ("Ctrl+T    Ctrl+Enter", mark("In a note: keep on top, add a to-do")),
    ]),
    (mark("More"), &[
        ("github.com", mark("Open a web address, or search the web for what you typed")),
        ("lock    sleep    restart", mark("Lock, sleep, restart, shut down, empty the Recycle Bin")),
        (mark("Uninstall apps"), mark("Choose an installed app and run its uninstaller")),
        (mark("Liquid Glass"), mark("Type a theme name to switch the look")),
        ("Ctrl+,", mark("Open this Settings window")),
        (mark("Extensions"), mark("Turn off the features you don't use")),
    ]),
];

enum Ctl {
    Toggle(bool),
    /// (giá trị lưu, nhãn), đang chọn
    Choice(Vec<(&'static str, String)>, usize),
    Themes(usize),
    /// Phím hiện tại, bị app khác giữ, được phép tắt
    Hotkey(String, bool, bool),
    Button(String),
    /// Alias của một kết quả: bấm để đổi, có nút xoá. `Row.id` là "alias:" + khoá kết quả.
    Alias(String),
    /// Ô chữ: bấm để sửa.
    Text(String),
    /// Số tăng giảm bằng − + hoặc ←→
    Step(String),
    Info(String),
    /// Tiêu đề nhóm trong Hướng dẫn
    Heading,
    /// Dòng hướng dẫn: title = phím/ví dụ, sub = giải thích
    Tip,
}
struct Row {
    id: String,
    title: String,
    sub: String,
    ctl: Ctl,
    icon: Option<(Glyph, Hue)>,
}
impl Row {
    fn new(id: impl Into<String>, title: impl Into<String>, sub: impl Into<String>, ctl: Ctl) -> Row {
        Row { id: id.into(), title: title.into(), sub: sub.into(), ctl, icon: None }
    }
    fn h(&self) -> f32 {
        match self.ctl { Ctl::Themes(_) => 52.0 + 2.0 * CARD_H + 14.0, Ctl::Heading => 50.0, Ctl::Tip => 44.0, _ => ROW }
    }
    fn focusable(&self) -> bool {
        !matches!(self.ctl, Ctl::Info(_) | Ctl::Heading | Ctl::Tip)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Hit { Section(usize), Row(usize), Opt(usize, usize), Theme(usize), Off(usize), Step(usize, bool) }

/// Việc phải làm sau khi thả `with` (có thể bơm message hoặc mở hộp thoại).
enum Do { Search, Reconfig, Addons, Rescan, Pick, Open(String), Record(String), Restyle, FullGuide, Preset }

struct Win {
    hwnd: HWND,
    sh: Sh,
    painter: Option<Painter>,
    scale: f32,
    section: usize,
    focus: usize,
    hover: Option<Hit>,
    hits: Vec<(R, Hit)>,
    recording: Option<String>,
    /// Đang sửa alias hoặc ô chữ: `Row.id`, chữ đang gõ.
    editing: Option<(String, String)>,
    /// Đang mở một cỡ tự đặt trong mục Quản lý cửa sổ.
    custom: Option<u32>,
    /// Nút (`Row.id`) đã bấm một lần, chờ bấm lại để chắc chắn.
    sure: Option<String>,
    msg: Option<String>,
    scroll: f32,
}

thread_local!(static S: RefCell<Option<Win>> = const { RefCell::new(None) });
fn with<T>(f: impl FnOnce(&mut Win) -> T) -> Option<T> {
    S.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}
/// Xem `ui::shutdown`.
pub fn release() {
    drop(S.take());
}

fn cfg(sh: &Sh, k: &str, d: &str) -> String {
    sh.config.borrow().get(k, d).to_string()
}
fn choice(opts: &[(&'static str, &'static str)], cur: &str) -> Ctl {
    let i = opts.iter().position(|o| o.0 == cur).unwrap_or(0);
    Ctl::Choice(opts.iter().map(|o| (o.0, tr(o.1).to_string())).collect(), i)
}
fn custom_dirs(sh: &Sh) -> Vec<String> {
    cfg(sh, "file_dirs", "").split(';').map(str::trim).filter(|d| !d.is_empty()).map(String::from).collect()
}

/// Icon và mô tả của một kết quả, đoán từ khoá: Cài đặt không dựng lại kết quả thật.
fn alias_kind(key: &str) -> (Glyph, Hue, String) {
    match key.split_once(':') {
        Some(("app", _)) => (Glyph::App, Hue::Bien, tr("Application").into()),
        Some(("cmd", c)) if c.starts_with("win-") => (Glyph::Window, Hue::La, tr("Window management").into()),
        Some(("sys", _)) => (Glyph::Power, Hue::Da, tr("System").into()),
        Some(("file", p)) => (Glyph::File, Hue::Nghe, p.into()),
        Some(("note", _)) => (Glyph::Note, Hue::Tim, tr("Notes").into()),
        _ => (Glyph::Gear, Hue::Da, "Vụt".into()),
    }
}

/// Chọn phần mềm tìm toàn máy. Phần mềm chưa cài vẫn hiện để biết là có thể dùng.
fn engine_row(sh: &Sh, on: bool, states: [State; 3]) -> Row {
    let mut opts: Vec<(&'static str, String)> = Engine::ALL.iter().zip(states).map(|(e, s)| {
        (e.key(), if s == State::Missing { tf("{} (not installed)", &[&e.name()]) } else { e.name().into() })
    }).collect();
    opts.push(("off", tr("Off").into()));
    let cur = crate::ext::files::engine(sh).and_then(|e| Engine::ALL.iter().position(|x| *x == e));
    let sub = match cur.map(|i| states[i]) {
        _ if !on => tr("Turned off in Extensions"),
        None => tr("Uses another app's index"),
        Some(State::Running) => tr("Running, shown in Files"),
        Some(State::Stopped) => tr("Not running, open it to use it"),
        Some(State::Missing) => tr("Not installed on this PC"),
    };
    Row::new("engine", tr("Search the whole PC"), sub, Ctl::Choice(opts, cur.unwrap_or(Engine::ALL.len())))
}

fn hotkey_row(sh: &Sh, id: &str, title: &str) -> Row {
    let key = arrange::hotkey(id);
    let fail = sh.hotkey_fail.borrow().contains(&key);
    let cur = arrange::combo(sh, id);
    let set = cur.is_some();
    Row::new(key, title, if fail { tr("In use by another app") } else { "" }, Ctl::Hotkey(cur.unwrap_or_else(|| tr("Off").into()), fail, set))
}
const POS: [(&str, &str); 9] = [("0", "↖"), ("1", "↑"), ("2", "↗"), ("3", "←"), ("4", "•"), ("5", "→"), ("6", "↙"), ("7", "↓"), ("8", "↘")];

/// Mục Quản lý cửa sổ: danh sách, hoặc một cỡ tự đặt đang sửa.
fn window_rows(sh: &Sh, custom: Option<u32>) -> Vec<Row> {
    let mut v = vec![];
    if let Some(c) = custom.and_then(|id| arrange::custom(sh, id)) {
        v.push(Row::new("cs_back", &c.name, tr("Custom size, saved as you change it"), Ctl::Button(tr("Back").into())));
        v.push(Row::new("cs_name", tr("Name"), tr("Type it in the search box to run this size"), Ctl::Text(c.name.clone())));
        v.push(Row::new("cs_w", tr("Width"), tr("Percent of the screen like 60%, or pixels like 800"), Ctl::Text(c.w.to_string())));
        v.push(Row::new("cs_h", tr("Height"), "", Ctl::Text(c.h.to_string())));
        v.push(Row::new("cs_pos", tr("Position"), "", Ctl::Choice(POS.iter().map(|p| (p.0, p.1.to_string())).collect(), c.pos)));
        v.push(Row::new("cs_dx", tr("Shift right"), tr("In pixels, negative goes left"), Ctl::Text(c.dx.to_string())));
        v.push(Row::new("cs_dy", tr("Shift down"), tr("In pixels, negative goes up"), Ctl::Text(c.dy.to_string())));
        v.push(hotkey_row(sh, &arrange::custom_id(c.id), tr("Shortcut")));
        v.push(Row::new("cs_del", tr("Delete this size"), tr("Its shortcut and alias are removed too"), Ctl::Button(tr("Delete").into())));
        return v;
    }
    let on = sh.on(ext::WINDOWS);
    v.push(Row::new(ext::WINDOWS, tr("Move and resize windows"), tr("From the search box or with shortcuts, on the window you're using"), Ctl::Toggle(on)));
    if !on {
        return v;
    }
    v.push(Row::new("win_root", tr("Show in search results"), tr("Off keeps only the shortcuts"), Ctl::Toggle(sh.config.borrow().flag("win_root", true))));
    v.push(Row::new("win_cycle", tr("Press again"), tr("Repeat a Half command to change it"), choice(&[("none", mark("Off")), ("sizes", "½ ⅓ ⅔"), ("displays", mark("Next screen"))], &cfg(sh, "win_cycle", "none"))));
    v.push(Row::new("win_gap", tr("Gap between windows"), tr("Also kept at the screen edges"), Ctl::Step(tf("{} px", &[&arrange::opts(sh).gap]))));
    v.push(Row::new("win_preset", tr("Ready-made shortcuts"), tr("Ctrl+Alt with arrows and letters, like Rectangle"), Ctl::Button(tr("Apply").into())));
    if arrange::ids(sh).iter().any(|id| arrange::combo(sh, id).is_some()) {
        v.push(Row::new("win_clear", tr("Turn off all window shortcuts"), "", Ctl::Button(tr("Turn all off").into())));
    }
    v.push(Row::new("head", tr("Custom sizes"), "", Ctl::Heading));
    for c in arrange::customs(sh) {
        let id = arrange::custom_id(c.id);
        let mut sub = arrange::custom_sub(&c);
        if let Some(k) = arrange::combo(sh, &id) {
            sub += &format!(" · {k}");
        }
        v.push(Row::new(id, c.name, sub, Ctl::Button(tr("Edit").into())));
    }
    v.push(Row::new("custom_new", tr("New custom size"), tr("Your own width, height and position"), Ctl::Button(tr("Create").into())));
    for (head, defs) in &layout::GROUPS {
        v.push(Row::new("head", tr(head), "", Ctl::Heading));
        v.extend(defs.iter().map(|d| hotkey_row(sh, d.id, tr(d.name))));
    }
    v
}

fn rows(sh: &Sh, section: usize, custom: Option<u32>) -> Vec<Row> {
    let mut v = vec![];
    match section {
        0 => {
            v.push(Row::new("auto", tr("Start with Windows"), tr("Runs quietly in the tray"), Ctl::Toggle(sys::autostart())));
            let langs: Vec<(&'static str, &'static str)> = i18n::LANGS.iter().map(|l| (l.0, l.1)).collect();
            v.push(Row::new("lang", tr("Language"), "", choice(&langs, &cfg(sh, "lang", "en"))));
            v.push(Row::new("number", tr("Number format"), tr("Used by the calculator"), choice(&[("vi", "1.234,5"), ("en", "1,234.5")], &cfg(sh, "number", number_default()))));
            v.push(Row::new(lunar::CONFIG, tr("Lunar calendar"), tr("Used for lunar dates, festivals and solar terms"), choice(&lunar::CALS.map(|c| (c.1, c.2)), &cfg(sh, lunar::CONFIG, "vn"))));
        }
        1 => {
            let cur = cfg(sh, "theme", "auto");
            v.push(Row::new("theme", tr("Theme"), tr("Liquid Glass blurs whatever is behind the window"), Ctl::Themes(THEMES.iter().position(|t| t.0 == cur).unwrap_or(0))));
            v.push(Row::new("glass_strength", tr("Glass tint"), tr("How much color covers the glass"), choice(&[("clear", mark("Clear")), ("normal", mark("Normal")), ("frosted", mark("Frosted"))], &cfg(sh, "glass_strength", "normal"))));
            v.push(Row::new("glass_blur", tr("Blur style"), tr("For the search window only"), choice(&[("auto", mark("Automatic")), ("acrylic", mark("Acrylic")), ("blur", mark("Light blur")), ("system", mark("Windows 11"))], &cfg(sh, "glass_blur", "auto"))));
        }
        2 => {
            for (k, name, def) in HOTKEYS {
                let cur = cfg(sh, k, def);
                let fail = sh.hotkey_fail.borrow().iter().any(|f| f == k);
                let sub = if !hotkey_on(sh, k) { tr("Turned off in Extensions") } else if fail { tr("In use by another app") } else if k == "hotkey" { tr("This shortcut is required") } else { "" };
                v.push(Row::new(k, tr(name), sub, Ctl::Hotkey(if cur == "off" { tr("Off").into() } else { cur }, fail, k != "hotkey")));
            }
            v.push(Row::new("go_windows", tr("Window shortcuts"), tr("Left half, maximize, next screen and more"), Ctl::Button(tr("Open").into())));
        }
        WINDOWS => return window_rows(sh, custom),
        EXTENSIONS => {
            for a in &ADDONS {
                let mut r = Row::new(a.key, tr(a.name), tr(a.sub), Ctl::Toggle(sh.on(a.key)));
                r.icon = Some((a.glyph, a.hue));
                v.push(r);
            }
        }
        ALIASES => {
            v.push(Row::new("alias_add", tr("Add an alias"), tr("Choose a result in the search window, then press Ctrl+Shift+A"), Ctl::Button(tr("Open Vụt").into())));
            for a in sh.aliases.borrow().list() {
                let (g, hue, sub) = alias_kind(&a.key);
                let title = if a.title.is_empty() { &a.key } else { &a.title };
                let mut r = Row::new(format!("alias:{}", a.key), title, sub, Ctl::Alias(a.alias.clone()));
                r.icon = Some((g, hue));
                v.push(r);
            }
        }
        6 => {
            let sub = if sh.on(ext::CLIP) { tr("Encrypted on this PC, never uploaded") } else { tr("Turned off in Extensions") };
            v.push(Row::new("clip_rec", tr("Clipboard recording"), sub, Ctl::Toggle(!sh.config.borrow().flag("clip_paused", false))));
            v.push(Row::new("clip_days", tr("Keep clipboard history"), "", choice(&[("7", mark("7 days")), ("30", mark("30 days")), ("90", mark("90 days")), ("0", mark("No limit"))], &cfg(sh, "clip_days", "30"))));
            v.push(Row::new("clip_max", tr("Maximum items"), "", choice(&[("200", "200"), ("500", "500"), ("1000", "1.000"), ("3000", "3.000")], &cfg(sh, "clip_max", "500"))));
        }
        7 => {
            let on = sh.on(ext::FILES);
            v.push(Row::new("file_root", tr("Show files in search results"), if on { tr("Matching files appear under apps in the All group") } else { tr("Turned off in Extensions") }, Ctl::Toggle(sh.config.borrow().flag("file_root", true))));
            v.push(engine_row(sh, on, win::engine::states()));
            let n = sh.files.borrow().len();
            v.push(Row::new("file_scan", tr("File index"), if !on { tr("Turned off in Extensions").to_string() } else if n == 0 { tr("Not built yet").to_string() } else { tf("{} files and folders", &[&n]) }, Ctl::Button(tr("Rebuild").into())));
            v.push(Row::new("file_add", tr("Add a folder"), tr("Search more places besides your user folders"), Ctl::Button(tr("Choose…").into())));
            let custom = custom_dirs(sh);
            for d in crate::ext::files::roots(sh) {
                let ds = d.to_string_lossy().into_owned();
                match custom.iter().position(|c| c.eq_ignore_ascii_case(&ds)) {
                    Some(i) => v.push(Row::new(format!("root:{i}"), ds, tr("Added by you"), Ctl::Button(tr("Remove").into()))),
                    None => v.push(Row::new("info", ds, tr("Built in"), Ctl::Info(String::new()))),
                }
            }
        }
        8 => {
            v.push(Row::new("notes", tr("Notes folder"), sh.notes_dir().to_string_lossy().into_owned(), Ctl::Button(tr("Open folder").into())));
            v.push(Row::new("data", tr("Data folder and config.ini"), sh.data.to_string_lossy().into_owned(), Ctl::Button(tr("Open folder").into())));
        }
        GUIDE => {
            v.push(Row::new("fullguide", tr("Full user guide"), tr("Opens in your browser, works offline"), Ctl::Button(tr("Open").into())));
            for (head, tips) in GUIDE_ROWS {
                v.push(Row::new("head", tr(head), "", Ctl::Heading));
                for (ex, what) in *tips {
                    v.push(Row::new("tip", tr(ex), tr(what), Ctl::Tip));
                }
            }
        }
        _ => {
            v.push(Row::new("ver", concat!("Vụt ", env!("CARGO_PKG_VERSION")), vut_core::rates::CREDIT, Ctl::Button(tr("Open rates provider").into())));
            let (p, wk) = sys::memory();
            v.push(Row::new("mem", tr("Memory in use"), tr("Includes this open window"), Ctl::Info(tf("{} MB private · {} MB total", &[&format!("{p:.1}"), &format!("{wk:.1}")]))));
            let n = sh.store.borrow().entries.len();
            v.push(Row::new("clipn", tr("Clipboard history"), "", Ctl::Info(tn(n, "{} item", "{} items"))));
        }
    }
    v
}

// ───────────────────────── Cửa sổ ─────────────────────────

/// Ghi hướng dẫn đầy đủ (HUONG-DAN.md đóng gói trong exe) ra HTML rồi mở bằng trình duyệt.
pub fn open_full_guide(sh: &Sh) {
    let html = vut_core::markdown::page(tr("User guide"), include_str!("../../HUONG-DAN.md"));
    let p = sh.data.join("huong-dan.html");
    if vut_core::config::write_atomic(&p, html.as_bytes()).is_ok() {
        shell::open(&p.to_string_lossy());
    }
}

pub fn is_open() -> bool {
    with(|_| ()).is_some()
}

pub fn open(sh: &Sh) {
    open_at(sh, None);
}

/// Mở (hoặc đưa lên) cửa sổ Cài đặt; `section`: nhảy tới mục đó.
pub fn open_at(sh: &Sh, section: Option<usize>) {
    if let Some(i) = section {
        if with(|s| s.set_section(i)).is_some() {
            redraw();
        }
    }
    if let Some(h) = with(|s| s.hwnd) {
        unsafe {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
        return;
    }
    unsafe {
        let Ok(m) = GetModuleHandleW(None) else { return };
        let inst: HINSTANCE = m.into();
        let cls = w("VutSettings");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        });
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = dx as f32 / 96.0;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { left: 0, top: 0, right: (W * scale).round() as i32, bottom: (H * scale).round() as i32 };
        let _ = AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), dx);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        let wa = mi.rcWork;
        let x = wa.left + (wa.right - wa.left - ww) / 2;
        let y = wa.top + ((wa.bottom - wa.top - wh) / 2).max(0);
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(cls.as_ptr()), PCWSTR(w(tr("Vụt Settings")).as_ptr()), style, x, y, ww, wh, None, None, Some(inst), None) else { return };
        S.with(|s| *s.borrow_mut() = Some(Win {
            hwnd, sh: sh.clone(), painter: None, scale, section: 0, focus: 0, hover: None, hits: vec![], recording: None, editing: None, custom: None, sure: None, msg: None, scroll: 0.0,
        }));
        with(|s| s.set_section(section.unwrap_or(0)));
        restyle();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Đổi bộ màu hoặc ngôn ngữ: áp lại cho cửa sổ (nếu đang mở).
pub fn restyle() {
    let Some((hwnd, t, blur)) = with(|s| (s.hwnd, current(&s.sh), blur_mode(&s.sh, true))) else { return };
    dress(hwnd, t, blur);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(w(tr("Vụt Settings")).as_ptr()));
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

pub fn redraw() {
    if let Some(h) = with(|s| s.hwnd) {
        unsafe { let _ = InvalidateRect(Some(h), None, false); }
    }
}

impl Win {
    fn theme(&self) -> &'static Theme {
        current(&self.sh)
    }
    fn ensure(&mut self) {
        let (pw, ph) = ((W * self.scale).round() as i32, (H * self.scale).round() as i32);
        let g = self.theme().glass;
        if self.painter.as_ref().is_none_or(|p| p.pw != pw || p.ph != ph || p.alpha != g) {
            self.painter = Painter::new(pw, ph, self.scale, g).ok();
        }
    }
    fn say(&mut self, s: impl Into<String>) {
        self.msg = Some(s.into());
        unsafe { SetTimer(Some(self.hwnd), T_MSG, 3200, None); }
    }
    fn rows(&self) -> Vec<Row> {
        rows(&self.sh, self.section, self.custom)
    }
    fn set_section(&mut self, i: usize) {
        self.section = i % SECTIONS.len();
        self.enter(None);
    }
    /// Về đầu mục hiện tại, hoặc mở cỡ tự đặt `custom`.
    fn enter(&mut self, custom: Option<u32>) {
        self.editing = None;
        self.sure = None;
        self.custom = custom;
        self.scroll = 0.0;
        self.focus = self.rows().iter().position(Row::focusable).unwrap_or(0);
    }
    /// Rời màn sửa cỡ tự đặt, chọn lại đúng dòng của nó. false = không ở màn đó.
    fn leave_custom(&mut self) -> bool {
        let Some(id) = self.custom else { return false };
        self.enter(None);
        let rows = self.rows();
        let id = arrange::custom_id(id);
        if let Some(i) = rows.iter().position(|r| r.id == id).or_else(|| rows.iter().position(|r| r.id == "custom_new")) {
            self.focus = i;
            self.reveal(&rows);
        }
        true
    }
    /// Bấm lần đầu thì hỏi lại, bấm lần nữa mới là thật.
    fn confirmed(&mut self, id: &str, ask: String) -> bool {
        if self.sure.take().as_deref() == Some(id) {
            return true;
        }
        self.sure = Some(id.into());
        self.say(ask);
        false
    }
    fn move_focus(&mut self, d: isize) {
        let rows = self.rows();
        let n = rows.len() as isize;
        if n == 0 {
            return;
        }
        let mut i = self.focus as isize;
        for _ in 0..n {
            i = (i + d).rem_euclid(n);
            if rows[i as usize].focusable() {
                break;
            }
        }
        self.focus = i as usize;
        self.reveal(&rows);
    }
    fn reveal(&mut self, rows: &[Row]) {
        let y: f32 = rows.iter().take(self.focus).map(Row::h).sum();
        let h = rows.get(self.focus).map_or(ROW, Row::h);
        let view = H - TOP - FOOT;
        if y < self.scroll { self.scroll = y; }
        if y + h > self.scroll + view { self.scroll = y + h - view; }
    }
    fn max_scroll(&self) -> f32 {
        let total: f32 = self.rows().iter().map(Row::h).sum();
        (total - (H - TOP - FOOT) + 12.0).max(0.0)
    }

    /// Lưu alias (trống = xoá). false = chưa lưu được, đã báo lý do.
    fn set_alias(&mut self, key: &str, text: &str) -> bool {
        use vut_core::alias::Error;
        let mut al = self.sh.aliases.borrow_mut();
        let title = al.list().iter().find(|a| a.key == key).map(|a| a.title.clone()).unwrap_or_default();
        let r = al.set(key, &title, text);
        drop(al);
        let rows = self.rows();
        // Danh sách xếp theo alias nên dòng vừa sửa có thể đổi chỗ
        let id = format!("alias:{key}");
        self.focus = rows.iter().position(|r| r.id == id).unwrap_or(self.focus.min(rows.len() - 1));
        self.reveal(&rows);
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        match &r {
            Ok(()) if text.trim().is_empty() => self.say(tr("Alias removed")),
            Ok(()) => self.say(tf("Alias “{}” set for {}", &[&text.trim(), &title])),
            Err(Error::Taken(o)) => self.say(tf("Already the alias of “{}”", &[o])),
            Err(Error::Write) => self.say(tr("Couldn't save this setting")),
        }
        r.is_ok()
    }
    /// Lưu một ô chữ của cỡ tự đặt. false = giá trị không hợp lệ, đã báo lý do.
    fn set_field(&mut self, id: &str, text: &str) -> bool {
        let Some(mut c) = self.custom.and_then(|n| arrange::custom(&self.sh, n)) else { return true };
        let text = text.trim();
        let shift = || text.parse::<i32>().ok().filter(|v| v.abs() <= layout::OFFSET_MAX);
        let ok = match id {
            "cs_name" => (!text.is_empty()).then(|| c.name = text.into()),
            "cs_w" => Dim::parse(text).map(|d| c.w = d),
            "cs_h" => Dim::parse(text).map(|d| c.h = d),
            "cs_dx" => shift().map(|v| c.dx = v),
            _ => shift().map(|v| c.dy = v),
        }.is_some();
        if ok {
            arrange::save_custom(&self.sh, &c);
        } else {
            self.say(match id {
                "cs_name" => tr("Give it a name"),
                "cs_w" | "cs_h" => tr("Type a percent like 60%, or pixels like 800"),
                _ => tr("Type a whole number, like 20 or -20"),
            });
        }
        ok
    }
    /// Phím khi đang sửa chữ. Chữ gõ vào đi qua WM_CHAR.
    fn edit_key(&mut self, vk: VIRTUAL_KEY, ctrl: bool) {
        let Some((id, mut text)) = self.editing.take() else { return };
        match vk {
            VK_ESCAPE => return,
            VK_RETURN => {
                let saved = match id.strip_prefix("alias:") {
                    Some(k) => self.set_alias(k, &text),
                    None => self.set_field(&id, &text),
                };
                if saved {
                    return;
                }
            }
            VK_BACK if ctrl => text.clear(),
            VK_BACK => { text.pop(); }
            _ => {}
        }
        self.editing = Some((id, text));
    }
    fn edit_char(&mut self, c: char) {
        if let Some((id, t)) = &mut self.editing {
            let max = if id.starts_with("alias:") { vut_core::alias::MAX } else { layout::NAME_MAX };
            if !c.is_control() && t.encode_utf16().count() + c.len_utf16() <= max {
                t.push(c);
            }
        }
    }

    /// Thao tác trên dòng `i`. `arg`: chỉ số lựa chọn; `delta`: ←/→.
    fn activate(&mut self, i: usize, arg: Option<usize>, delta: Option<isize>) -> Vec<Do> {
        let rows = self.rows();
        let Some(r) = rows.get(i) else { return vec![] };
        self.focus = i;
        if self.sure.as_ref().is_some_and(|s| *s != r.id) {
            self.sure = None;
        }
        let sh = self.sh.clone();
        let set = |k: &str, v: &str| sh.config.borrow_mut().set(k, v);
        let pick = |cur: usize, n: usize| match (arg, delta) {
            (Some(a), _) => a.min(n - 1),
            (None, Some(d)) => (cur as isize + d).rem_euclid(n as isize) as usize,
            _ => (cur + 1) % n,
        };
        match (&r.ctl, r.id.as_str()) {
            (Ctl::Toggle(on), id) => {
                let want = match delta { Some(d) => d > 0, None => !on };
                if want == *on {
                    return vec![];
                }
                match id {
                    "auto" => {
                        if !sys::set_autostart(want) {
                            self.say(tr("Couldn't save this setting"));
                        }
                        vec![]
                    }
                    "clip_rec" => { set("clip_paused", if want { "0" } else { "1" }); vec![Do::Reconfig] }
                    "file_root" | "win_root" => { set(id, if want { "1" } else { "0" }); vec![] }
                    _ if ADDONS.iter().any(|a| a.key == id) => { set(id, if want { "1" } else { "0" }); vec![Do::Addons] }
                    _ => vec![],
                }
            }
            (Ctl::Choice(opts, cur), "cs_pos") => {
                if let Some(mut c) = self.custom.and_then(|n| arrange::custom(&sh, n)) {
                    c.pos = pick(*cur, opts.len());
                    arrange::save_custom(&sh, &c);
                }
                vec![]
            }
            (Ctl::Step(_), _) => {
                // Ô khoảng hở là số duy nhất hiện có; Enter không đổi gì
                let v = arrange::opts(&sh).gap + 2 * delta.unwrap_or(0) as i32;
                set("win_gap", &v.clamp(0, layout::GAP_MAX).to_string());
                vec![]
            }
            (Ctl::Text(s), id) if delta.is_none() => {
                self.editing = Some((id.into(), s.clone()));
                vec![]
            }
            (Ctl::Button(_), _) if delta.is_some() => vec![],
            (_, "go_windows") => { self.set_section(WINDOWS); vec![] }
            (_, "win_preset") => {
                let n = arrange::preset(&sh).replaces;
                if n > 0 && !self.confirmed("win_preset", tf("This replaces {} shortcuts you set. Press again to continue", &[&n])) {
                    return vec![];
                }
                vec![Do::Preset]
            }
            (_, "win_clear") => {
                if !self.confirmed("win_clear", tr("This turns off every window shortcut. Press again to continue").into()) {
                    return vec![];
                }
                for id in arrange::ids(&sh) {
                    sh.config.borrow_mut().remove(&arrange::hotkey(&id));
                }
                self.focus = self.focus.saturating_sub(1);
                vec![Do::Reconfig]
            }
            (_, "custom_new") => {
                let id = arrange::new_custom(&sh).id;
                self.enter(Some(id));
                vec![]
            }
            (_, "cs_back") => { self.leave_custom(); vec![] }
            (_, "cs_del") => {
                if !self.confirmed("cs_del", tr("Delete this size? Press again to continue").into()) {
                    return vec![];
                }
                if let Some(id) = self.custom { arrange::remove_custom(&sh, id); }
                self.leave_custom();
                vec![Do::Reconfig]
            }
            (Ctl::Button(_), id) if id.starts_with("custom-") => {
                self.enter(id["custom-".len()..].parse().ok());
                vec![]
            }
            (Ctl::Choice(opts, cur), id) => {
                let n = pick(*cur, opts.len());
                set(id, opts[n].0);
                vec![Do::Reconfig]
            }
            (Ctl::Themes(cur), _) => {
                let n = pick(*cur, THEMES.len());
                set("theme", THEMES[n].0);
                vec![Do::Reconfig, Do::Restyle]
            }
            (Ctl::Hotkey(..), id) => vec![Do::Record(id.into())],
            (_, "file_scan") if !sh.on(ext::FILES) => {
                self.say(tr("Turned off in Extensions"));
                vec![]
            }
            (_, "file_scan") => {
                self.say(tr("Rebuilding the file index…"));
                vec![Do::Rescan]
            }
            (_, "alias_add") => vec![Do::Search],
            (Ctl::Alias(a), id) if delta.is_none() => {
                self.editing = Some((id.into(), a.clone()));
                vec![]
            }
            (_, "file_add") => vec![Do::Pick],
            (_, "fullguide") => vec![Do::FullGuide],
            (_, id) if id.starts_with("root:") => {
                let k: usize = id[5..].parse().unwrap_or(usize::MAX);
                let mut c = custom_dirs(&sh);
                if k < c.len() {
                    c.remove(k);
                    set("file_dirs", &c.join(";"));
                    self.focus = self.focus.saturating_sub(1);
                }
                vec![Do::Rescan]
            }
            (_, "notes") => {
                let d = sh.notes_dir();
                let _ = std::fs::create_dir_all(&d);
                vec![Do::Open(d.to_string_lossy().into_owned())]
            }
            (_, "data") => vec![Do::Open(sh.data.to_string_lossy().into_owned())],
            (_, "ver") => vec![Do::Open("https://www.exchangerate-api.com".into())],
            _ => vec![],
        }
    }
}

fn run(dos: Vec<Do>) {
    for d in dos {
        match d {
            Do::Search => app::show(ext::Tab::All),
            Do::Reconfig => app::exec(vec![Op::Reconfigure]),
            Do::Addons => app::reload_addons(),
            Do::Restyle => restyle(),
            Do::Rescan => app::rescan_files(),
            Do::FullGuide => { with(|s| s.sh.clone()).inspect(open_full_guide); }
            Do::Open(p) => { shell::open(&p); }
            Do::Pick => {
                let Some((hwnd, sh)) = with(|s| (s.hwnd, s.sh.clone())) else { continue };
                if let Some(p) = pick_folder(hwnd) {
                    let mut c = custom_dirs(&sh);
                    let ps = p.to_string_lossy().into_owned();
                    if !c.iter().any(|x| x.eq_ignore_ascii_case(&ps)) {
                        c.push(ps);
                        sh.config.borrow_mut().set("file_dirs", &c.join(";"));
                        app::rescan_files();
                        with(|s| s.say(tr("Folder added, indexing…")));
                    }
                }
            }
            Do::Preset => {
                let Some(sh) = with(|s| s.sh.clone()) else { continue };
                let set = arrange::preset(&sh).set;
                for (k, v) in &set {
                    sh.config.borrow_mut().set(k, v);
                }
                app::hotkeys();
                let bad = set.iter().filter(|s| sh.hotkey_fail.borrow().contains(&s.0)).count();
                with(|s| s.say(if bad > 0 { tf("{} shortcuts set, {} are in use by other apps", &[&(set.len() - bad), &bad]) } else { tf("{} shortcuts set", &[&set.len()]) }));
            }
            Do::Record(k) => {
                app::unregister_hotkeys();
                with(|s| s.recording = Some(k));
            }
        }
    }
    // Đổi ngôn ngữ, bộ màu: cửa sổ này cũng đổi theo
    restyle();
    redraw();
}

fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let o = d.GetOptions().ok()?;
        d.SetOptions(o | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(Some(owner)).ok()?;
        let it = d.GetResult().ok()?;
        let p = it.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

fn record(vk: u16) {
    let Some((key, sh)) = with(|s| s.recording.clone().map(|k| (k, s.sh.clone()))).flatten() else { return };
    if matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
        return;
    }
    if vk == VK_ESCAPE.0 {
        with(|s| s.recording = None);
        app::hotkeys();
        redraw();
        return;
    }
    let Some(c) = sys::pressed_combo(vk) else {
        with(|s| s.say(tr("Include Ctrl, Alt or Win")));
        redraw();
        return;
    };
    if arrange::taken(&sh, &key, &c) {
        with(|s| s.say(tf("{} is already used by another Vụt command", &[&c])));
        redraw();
        return;
    }
    sh.config.borrow_mut().set(&key, &c);
    with(|s| s.recording = None);
    app::hotkeys();
    let bad = sh.hotkey_fail.borrow().contains(&key);
    with(|s| s.say(if bad { tf("Another app is using {}, pick a different one", &[&c]) } else { tf("Shortcut set to {}", &[&c]) }));
    redraw();
}

fn cancel_record() {
    if with(|s| s.editing.take().is_some()) == Some(true) {
        redraw();
    }
    if with(|s| s.recording.take().is_some()) == Some(true) {
        app::hotkeys();
        redraw();
    }
}

// ───────────────────────── Vẽ ─────────────────────────

impl Win {
    fn draw(&mut self) {
        self.ensure();
        let Some(p) = self.painter.take() else { return };
        let t = self.theme();
        let mut hits = vec![];
        p.begin();
        if t.glass {
            let a = glass_alpha(&self.sh, true);
            p.clear(0, 0.0);
            p.fill_grad_a(R::new(SIDE, 0.0, W - SIDE, H), 0.0, (t.bg_top, a), (t.bg, (a + 0.08).min(0.95)), true);
            p.fill(R::new(0.0, 0.0, SIDE, H), 0.0, t.bg, (a + 0.12).min(0.95));
            p.fill_grad_a(R::new(0.0, 0.0, W, 120.0), 0.0, (0xFFFFFF, if t.light { 0.25 } else { 0.06 }), (0xFFFFFF, 0.0), true);
        } else {
            p.fill(R::new(0.0, 0.0, W, H), 0.0, t.bg_top, 1.0);
            p.fill(R::new(0.0, 0.0, SIDE, H), 0.0, t.bg, 1.0);
        }
        p.fill(R::new(SIDE, 0.0, 1.0, H), 0.0, t.line.0, t.line.1);

        // Danh mục
        p.mark(24.0, 24.0, 20.0, t.accent);
        p.text("Vụt", R::new(54.0, 18.0, 120.0, 32.0), Font::Mid, t.text, Al::L);
        for (i, (name, g)) in SECTIONS.iter().enumerate() {
            let r = R::new(12.0, 76.0 + i as f32 * 42.0, SIDE - 24.0, 38.0);
            let on = i == self.section;
            if on {
                if t.glass { p.glass(r, 10.0, t.accent, if t.light { 0.18 } else { 0.22 }, t.light); } else { p.fill(r, 10.0, t.text, if t.light { 0.07 } else { 0.09 }); }
            } else if self.hover == Some(Hit::Section(i)) {
                p.fill(r, 10.0, t.text, 0.045);
            }
            p.glyph(*g, r.x + 12.0, r.y + 10.0, 18.0, if on { t.accent_text() } else { t.dim });
            p.text(tr(name), R::new(r.x + 42.0, r.y, r.w - 48.0, r.h), Font::Body, if on { t.text } else { t.dim }, Al::L);
            hits.push((r, Hit::Section(i)));
        }
        p.text(tr("Esc to close"), R::new(24.0, H - 36.0, SIDE - 36.0, 24.0), Font::Small, t.faint, Al::L);

        // Nội dung
        let cx = SIDE + 32.0;
        let cw = W - SIDE - 64.0;
        p.text(tr(SECTIONS[self.section].0), R::new(cx, 22.0, cw, 40.0), Font::Head, t.text, Al::L);
        let rows = self.rows();
        let area = R::new(SIDE + 1.0, TOP - 6.0, W - SIDE - 1.0, H - TOP - FOOT + 6.0);
        p.clip(area);
        let mut y = TOP - self.scroll;
        for (i, r) in rows.iter().enumerate() {
            let h = r.h();
            if y + h >= area.y && y <= area.bottom() {
                self.draw_row(&p, t, i, r, R::new(cx - 14.0, y, cw + 28.0, h - 6.0), &mut hits);
            }
            y += h;
        }
        p.unclip();
        let total: f32 = rows.iter().map(Row::h).sum();
        let view = H - TOP - FOOT;
        if total > view {
            let bh = (view * view / total).max(30.0);
            let by = TOP + (view - bh) * self.scroll / (total - view + 12.0).max(1.0);
            p.fill(R::new(W - 10.0, by, 4.0, bh), 2.0, t.text, 0.18);
        }

        // Chân: thông báo hoặc gợi ý phím
        let fy = H - FOOT;
        p.fill(R::new(SIDE + 20.0, fy, W - SIDE - 40.0, 1.0), 0.0, t.line.0, t.line.1);
        let foot = if self.recording.is_some() {
            (tr("Press the new shortcut… Esc to cancel").to_string(), t.accent_text())
        } else if let Some(m) = &self.msg {
            (m.clone(), t.text)
        } else if let Some((id, _)) = &self.editing {
            (if id.starts_with("alias:") { tr("Type the new alias · Enter to save · Esc to cancel") } else { tr("Enter to save · Esc to cancel") }.to_string(), t.accent_text())
        } else if self.custom.is_some() {
            (tr("↑↓ choose · Enter change · Esc back to the list").to_string(), t.faint)
        } else if self.section == ALIASES {
            (tr("↑↓ choose · Enter change · Del remove · Ctrl+Tab next section").to_string(), t.faint)
        } else {
            (tr("↑↓ choose · ←→ change · Enter toggle · Ctrl+Tab next section").to_string(), t.faint)
        };
        p.text(&foot.0, R::new(cx, fy, cw, FOOT), Font::Small, foot.1, Al::L);

        p.end();
        self.hits = hits;
        self.painter = Some(p);
    }

    fn draw_row(&self, p: &Painter, t: &Theme, i: usize, r: &Row, b: R, hits: &mut Vec<(R, Hit)>) {
        match r.ctl {
            Ctl::Heading => {
                p.text(&r.title, R::new(b.x + 14.0, b.y + 14.0, b.w - 28.0, 30.0), Font::Title, t.accent_text(), Al::L);
                p.fill(R::new(b.x + 14.0, b.bottom() - 2.0, b.w - 28.0, 1.0), 0.0, t.line.0, t.line.1);
                return;
            }
            Ctl::Tip => {
                // Cột trái: phím hoặc câu gõ thử trong ô như phím bấm; cột phải: giải thích
                let kw = (p.measure(&r.title, Font::Label) + 22.0).min(250.0);
                let kb = R::new(b.x + 14.0, b.y + 7.0, kw, 28.0);
                p.fill(kb, 7.0, t.text, if t.light { 0.06 } else { 0.08 });
                p.stroke(kb, 7.0, t.line);
                p.text(&r.title, R::new(kb.x + 11.0, kb.y, kw - 16.0, kb.h), Font::Label, t.text, Al::L);
                p.text(&r.sub, R::new(b.x + 280.0, b.y, b.right() - b.x - 294.0, b.h), Font::Body, t.dim, Al::L);
                return;
            }
            _ => {}
        }
        let focused = i == self.focus && r.focusable();
        if focused {
            p.fill(b, 12.0, t.text, if t.light { 0.045 } else { 0.06 });
            p.fill(R::new(b.x, b.y + 14.0, 3.0, (b.h - 28.0).min(32.0)), 1.5, t.accent, 1.0);
        } else if self.hover == Some(Hit::Row(i)) {
            p.fill(b, 12.0, t.text, 0.03);
        }
        if r.focusable() {
            hits.push((b, Hit::Row(i)));
        }
        let mut x = b.x + 14.0;
        if let Some((g, hue)) = r.icon {
            let c = t.hue(hue);
            let tile = R::new(x, b.y + b.h / 2.0 - 16.0, 32.0, 32.0);
            p.fill(tile, 9.0, c, if t.light { 0.13 } else { 0.15 });
            p.glyph(g, tile.x + 7.0, tile.y + 7.0, 18.0, c);
            x += 46.0;
        }
        let right = b.right() - 14.0;
        let head = R::new(x, b.y, b.w, if matches!(r.ctl, Ctl::Themes(_)) { 52.0 } else { b.h });
        // Chừa chỗ cho điều khiển bên phải
        let ctl_w = match &r.ctl {
            Ctl::Toggle(_) => 60.0,
            Ctl::Choice(o, _) => o.iter().map(|o| p.measure(&o.1, Font::Small) + 26.0).sum::<f32>() + 8.0,
            Ctl::Hotkey(..) => 220.0,
            Ctl::Alias(s) => p.measure(self.edit_text(r).unwrap_or(s), Font::Label).max(28.0) + 62.0 + p.measure(tr("Remove"), Font::Small),
            Ctl::Text(s) => p.measure(self.edit_text(r).unwrap_or(s), Font::Label).max(28.0) + 34.0,
            Ctl::Step(_) => 152.0,
            Ctl::Button(s) => p.measure(s, Font::Label) + 40.0,
            Ctl::Info(s) => p.measure(s, Font::Small) + 10.0,
            Ctl::Themes(_) | Ctl::Heading | Ctl::Tip => 0.0,
        };
        let tw = (right - x - ctl_w - 16.0).max(80.0);
        if r.sub.is_empty() {
            p.text(&r.title, R::new(x, head.y, tw, head.h), Font::Title, t.text, Al::L);
        } else {
            let cy = head.y + head.h / 2.0;
            p.text(&r.title, R::new(x, cy - 21.0, tw, 22.0), Font::Title, t.text, Al::L);
            p.text(&r.sub, R::new(x, cy + 1.0, tw, 20.0), Font::Small, t.faint, Al::L);
        }
        let cy = head.y + head.h / 2.0;
        match &r.ctl {
            Ctl::Toggle(on) => {
                let s = R::new(right - 46.0, cy - 12.0, 46.0, 24.0);
                if *on {
                    p.fill(s, 12.0, t.accent, 1.0);
                    p.fill(R::new(s.right() - 21.0, s.y + 3.0, 18.0, 18.0), 9.0, t.on_accent, 1.0);
                } else {
                    p.fill(s, 12.0, t.text, if t.light { 0.10 } else { 0.14 });
                    p.fill(R::new(s.x + 3.0, s.y + 3.0, 18.0, 18.0), 9.0, t.dim, 1.0);
                }
            }
            Ctl::Choice(opts, cur) => {
                let total: f32 = opts.iter().map(|o| p.measure(&o.1, Font::Small) + 26.0).sum();
                let box_ = R::new(right - total - 6.0, cy - 17.0, total + 6.0, 34.0);
                p.fill(box_, 17.0, t.text, if t.light { 0.06 } else { 0.08 });
                let mut sx = box_.x + 3.0;
                for (k, o) in opts.iter().enumerate() {
                    let ow = p.measure(&o.1, Font::Small) + 26.0;
                    let seg = R::new(sx, box_.y + 3.0, ow, 28.0);
                    if k == *cur {
                        if t.glass { p.glass(seg, 14.0, t.accent, if t.light { 0.22 } else { 0.30 }, t.light); } else { p.fill(seg, 14.0, t.accent, 1.0); }
                    } else if self.hover == Some(Hit::Opt(i, k)) {
                        p.fill(seg, 14.0, t.text, 0.06);
                    }
                    let fg = if k == *cur { if t.glass { t.text } else { t.on_accent } } else { t.dim };
                    p.text(&o.1, seg, Font::Small, fg, Al::C);
                    hits.push((seg, Hit::Opt(i, k)));
                    sx += ow;
                }
            }
            Ctl::Hotkey(cur, fail, can_off) => {
                let rec = self.recording.as_ref().is_some_and(|k| *k == r.id);
                let label = if rec { tr("Press keys…").to_string() } else { cur.clone() };
                let lw = p.measure(&label, Font::Label) + 30.0;
                let mut kx = right;
                if *can_off && !rec {
                    let ow = p.measure(tr("Turn off"), Font::Small) + 20.0;
                    let ob = R::new(kx - ow, cy - 14.0, ow, 28.0);
                    if self.hover == Some(Hit::Off(i)) { p.fill(ob, 8.0, t.text, 0.06); }
                    p.text(tr("Turn off"), ob, Font::Small, t.dim, Al::C);
                    hits.push((ob, Hit::Off(i)));
                    kx = ob.x - 8.0;
                }
                let kb = R::new(kx - lw, cy - 16.0, lw, 32.0);
                if rec {
                    p.fill(kb, 9.0, t.accent, 0.22);
                    p.stroke(kb, 9.0, Rgba(t.accent, 0.9));
                } else {
                    p.fill(kb, 9.0, t.text, if t.light { 0.06 } else { 0.08 });
                    p.stroke(kb, 9.0, if *fail { Rgba(t.danger, 0.8) } else { t.line });
                }
                p.text(&label, kb, Font::Label, if rec { t.accent_text() } else { t.text }, Al::C);
            }
            Ctl::Step(label) => {
                let b = R::new(right - 136.0, cy - 17.0, 136.0, 34.0);
                p.fill(b, 17.0, t.text, if t.light { 0.06 } else { 0.08 });
                for (up, x, s) in [(false, b.x + 3.0, "−"), (true, b.right() - 35.0, "+")] {
                    let k = R::new(x, b.y + 3.0, 32.0, 28.0);
                    p.fill(k, 14.0, t.text, if self.hover == Some(Hit::Step(i, up)) { 0.12 } else { 0.05 });
                    p.text(s, k, Font::Label, t.text, Al::C);
                    hits.push((k, Hit::Step(i, up)));
                }
                p.text(label, R::new(b.x + 35.0, b.y, b.w - 70.0, b.h), Font::Label, t.text, Al::C);
            }
            Ctl::Alias(cur) | Ctl::Text(cur) => {
                let edit = self.edit_text(r);
                let label = edit.unwrap_or(cur);
                let removable = matches!(r.ctl, Ctl::Alias(_));
                let ow = p.measure(tr("Remove"), Font::Small) + 20.0;
                let ob = if removable { R::new(right - ow, cy - 14.0, ow, 28.0) } else { R::new(right + 8.0, cy, 0.0, 0.0) };
                if edit.is_none() && removable {
                    if self.hover == Some(Hit::Off(i)) { p.fill(ob, 8.0, t.text, 0.06); }
                    p.text(tr("Remove"), ob, Font::Small, t.dim, Al::C);
                    hits.push((ob, Hit::Off(i)));
                }
                let tw = p.measure(label, Font::Label);
                let lw = tw.max(28.0) + 30.0;
                let kb = R::new(ob.x - 8.0 - lw, cy - 16.0, lw, 32.0);
                if edit.is_some() {
                    p.fill(kb, 9.0, t.accent, 0.22);
                    p.stroke(kb, 9.0, Rgba(t.accent, 0.9));
                    p.fill(R::new(kb.x + (lw + tw) / 2.0 + 1.5, cy - 8.0, 1.5, 16.0), 0.0, t.accent_text(), 1.0);
                } else {
                    p.fill(kb, 9.0, t.text, if t.light { 0.06 } else { 0.08 });
                    p.stroke(kb, 9.0, t.line);
                }
                p.text(label, kb, Font::Label, t.text, Al::C);
            }
            Ctl::Button(s) => {
                let bw = p.measure(s, Font::Label) + 30.0;
                let bb = R::new(right - bw, cy - 16.0, bw, 32.0);
                if t.glass { p.glass(bb, 10.0, t.bg_top, if t.light { 0.5 } else { 0.10 }, t.light); } else { p.fill(bb, 10.0, t.text, if t.light { 0.07 } else { 0.09 }); }
                p.stroke(bb, 10.0, t.line);
                p.text(s, bb, Font::Label, t.text, Al::C);
            }
            Ctl::Info(s) => p.text(s, R::new(right - ctl_w, head.y, ctl_w, head.h), Font::Small, t.dim, Al::R),
            Ctl::Heading | Ctl::Tip => {}
            Ctl::Themes(cur) => {
                let cols = 4.0;
                let gap = 12.0;
                let cwid = (right - x - gap * (cols - 1.0)) / cols;
                for (k, (key, name)) in THEMES.iter().enumerate() {
                    let (cxk, ry) = ((k % 4) as f32, (k / 4) as f32);
                    let c = R::new(x + cxk * (cwid + gap), b.y + 52.0 + ry * (CARD_H + 10.0), cwid, CARD_H - 4.0);
                    self.theme_card(p, t, key, tr(name), c, k == *cur, self.hover == Some(Hit::Theme(k)));
                    hits.push((c, Hit::Theme(k)));
                }
            }
        }
    }

    /// Chữ đang gõ, nếu dòng này đang được sửa.
    fn edit_text(&self, r: &Row) -> Option<&str> {
        self.editing.as_ref().filter(|e| r.id == e.0).map(|e| e.1.as_str())
    }

    /// Ô xem trước một bộ màu: khung tìm kiếm thu nhỏ, vài dòng, dòng đang chọn.
    fn theme_card(&self, p: &Painter, t: &Theme, key: &str, name: &str, c: R, on: bool, hover: bool) {
        let pv = R::new(c.x, c.y, c.w, c.h - 26.0);
        let mini = |th: &Theme, r: R| {
            if th.glass {
                // Hình nền giả để thấy độ trong
                p.fill_grad(r, 10.0, 0x6FB8FF, 0xE6A3E0, false);
                p.fill_grad_a(R::new(r.x, r.y + r.h * 0.45, r.w, r.h * 0.55), 10.0, (0xFFD27A, 0.0), (0xFFB36B, 0.9), true);
                p.glass(r.inset(6.0, 6.0), 8.0, th.bg_top, if th.light { 0.55 } else { 0.45 }, th.light);
            } else {
                p.fill_grad(r, 10.0, th.bg_top, th.bg, true);
            }
            let inner = r.inset(12.0, 12.0);
            p.fill(R::new(inner.x, inner.y, inner.w, 10.0), 5.0, th.text, 0.14);
            p.fill(R::new(inner.x + 2.0, inner.y + 4.0, 4.0, 3.0), 1.5, th.accent, 1.0);
            p.fill(R::new(inner.x, inner.y + 17.0, inner.w, 11.0), 4.0, th.accent, if th.light { 0.30 } else { 0.32 });
            p.fill(R::new(inner.x + 4.0, inner.y + 20.5, inner.w * 0.45, 4.0), 2.0, th.text, 0.85);
            p.fill(R::new(inner.x + 4.0, inner.y + 34.0, inner.w * 0.6, 4.0), 2.0, th.dim, 0.8);
            p.fill(R::new(inner.x + 4.0, inner.y + 44.0, inner.w * 0.38, 4.0), 2.0, th.dim, 0.6);
        };
        let win_light = sys::light_theme();
        if key == "auto" {
            p.clip(R::new(pv.x, pv.y, pv.w / 2.0, pv.h));
            mini(&DARK, pv);
            p.unclip();
            p.clip(R::new(pv.x + pv.w / 2.0, pv.y, pv.w / 2.0, pv.h));
            mini(&LIGHT, pv);
            p.unclip();
        } else {
            mini(by_key(key, win_light), pv);
        }
        p.stroke(pv, 10.0, t.line);
        if on {
            p.stroke(pv.inset(-2.0, -2.0), 12.0, Rgba(t.accent, 1.0));
            p.stroke(pv.inset(-3.0, -3.0), 13.0, Rgba(t.accent, 1.0));
        } else if hover {
            p.stroke(pv.inset(-2.0, -2.0), 12.0, Rgba(t.text, 0.25));
        }
        p.text(name, R::new(c.x, pv.bottom() + 2.0, c.w, 24.0), Font::Small, if on { t.text } else { t.dim }, Al::C);
    }
}

// ───────────────────────── Thông điệp ─────────────────────────

fn hit_at(l: LPARAM) -> Option<Hit> {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as f32, (l.0 >> 16 & 0xFFFF) as i16 as f32);
    with(|s| {
        let (x, y) = (x / s.scale, y / s.scale);
        let in_list = (TOP - 6.0..H - FOOT).contains(&y);
        s.hits.iter().rev().find(|(r, h)| r.has(x, y) && (matches!(h, Hit::Section(_)) || in_list)).map(|h| h.1)
    }).flatten()
}

fn click(l: LPARAM) {
    if with(|s| s.recording.is_some() || s.editing.is_some()) == Some(true) {
        cancel_record();
        return;
    }
    let dos = with(|s| match hit_at_inner(s, l) {
        Some(Hit::Section(i)) => { s.set_section(i); vec![] }
        Some(Hit::Row(i)) => {
            // Toggle, nút và phím tắt chạy khi bấm cả dòng; lựa chọn thì chỉ chọn dòng
            let rows = s.rows();
            match rows.get(i).map(|r| &r.ctl) {
                Some(Ctl::Choice(..)) | Some(Ctl::Themes(_)) | Some(Ctl::Info(_)) | Some(Ctl::Step(_)) => { s.focus = i; vec![] }
                _ => s.activate(i, None, None),
            }
        }
        Some(Hit::Opt(i, k)) => s.activate(i, Some(k), None),
        Some(Hit::Step(i, up)) => s.activate(i, None, Some(if up { 1 } else { -1 })),
        Some(Hit::Theme(k)) => {
            let i = s.rows().iter().position(|r| matches!(r.ctl, Ctl::Themes(_))).unwrap_or(0);
            s.activate(i, Some(k), None)
        }
        Some(Hit::Off(i)) => {
            s.focus = i;
            let id = s.rows()[i].id.clone();
            if let Some(k) = id.strip_prefix("alias:") {
                s.set_alias(k, "");
                return vec![];
            }
            if id.starts_with("hotkey") {
                s.sh.config.borrow_mut().set(&id, "off");
            }
            vec![Do::Reconfig]
        }
        None => vec![],
    }).unwrap_or_default();
    run(dos);
}
fn hit_at_inner(s: &Win, l: LPARAM) -> Option<Hit> {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as f32 / s.scale, (l.0 >> 16 & 0xFFFF) as i16 as f32 / s.scale);
    let in_list = (TOP - 6.0..H - FOOT).contains(&y);
    s.hits.iter().rev().find(|(r, h)| r.has(x, y) && (matches!(h, Hit::Section(_)) || in_list)).map(|h| h.1)
}

/// true = đã xử lý.
fn key(vk: VIRTUAL_KEY) -> bool {
    let (c, shift) = (sys::down(VK_CONTROL), sys::down(VK_SHIFT));
    let dos = with(|s| {
        match vk {
            VK_ESCAPE => return (!s.leave_custom()).then(Vec::new),
            VK_UP | VK_DOWN if s.section == GUIDE || !s.rows().iter().any(Row::focusable) => {
                let d = if vk == VK_UP { -1.0 } else { 1.0 };
                s.scroll = (s.scroll + d * ROW).clamp(0.0, s.max_scroll());
            }
            VK_UP => s.move_focus(-1),
            VK_DOWN => s.move_focus(1),
            VK_TAB if c => { let n = SECTIONS.len(); s.set_section(if shift { s.section + n - 1 } else { s.section + 1 }); }
            VK_TAB => s.move_focus(if shift { -1 } else { 1 }),
            VK_PRIOR => { let n = SECTIONS.len(); s.set_section(s.section + n - 1); }
            VK_NEXT => s.set_section(s.section + 1),
            VK_LEFT | VK_RIGHT => {
                let d = if vk == VK_LEFT { -1 } else { 1 };
                let f = s.focus;
                return Some(s.activate(f, None, Some(d)));
            }
            VK_DELETE => {
                let id = s.rows().get(s.focus).map(|r| r.id.clone()).unwrap_or_default();
                s.set_alias(id.strip_prefix("alias:")?, "");
            }
            // Dấu cách mở ô sửa thì chính nó cũng bị gõ vào
            VK_SPACE if matches!(s.rows().get(s.focus).map(|r| &r.ctl), Some(Ctl::Alias(_) | Ctl::Text(_))) => {}
            VK_RETURN | VK_SPACE => {
                let f = s.focus;
                return Some(s.activate(f, None, None));
            }
            _ => return None,
        }
        Some(vec![])
    }).flatten();
    match dos {
        // Esc vừa đưa từ màn sửa về danh sách
        None if vk == VK_ESCAPE => { redraw(); true }
        None => false,
        Some(d) if vk == VK_ESCAPE && d.is_empty() => {
            if let Some(h) = with(|s| s.hwnd) {
                unsafe { let _ = DestroyWindow(h); }
            }
            true
        }
        Some(d) => {
            run(d);
            true
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            with(|s| {
                s.draw();
                if let Some(p) = &s.painter { p.blit(dc); }
            });
            let _ = EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => click(l),
        WM_MOUSEMOVE => {
            let n = hit_at(l);
            if with(|s| { let ch = s.hover != n; s.hover = n; ch }) == Some(true) {
                redraw();
            }
        }
        WM_MOUSEWHEEL => {
            let d = (wp.0 >> 16) as i16 as f32 / 120.0;
            with(|s| { s.scroll = (s.scroll - d * ROW).clamp(0.0, s.max_scroll()); });
            redraw();
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if with(|s| s.recording.is_some()) == Some(true) {
                record(wp.0 as u16);
                return LRESULT(0);
            }
            if m == WM_KEYDOWN && with(|s| s.editing.is_some()) == Some(true) {
                let ctrl = sys::down(VK_CONTROL);
                with(|s| s.edit_key(VIRTUAL_KEY(wp.0 as u16), ctrl));
                redraw();
                return LRESULT(0);
            }
            if m == WM_KEYDOWN && key(VIRTUAL_KEY(wp.0 as u16)) {
                redraw();
                return LRESULT(0);
            }
            return DefWindowProcW(h, m, wp, l);
        }
        WM_CHAR if with(|s| s.editing.is_some()) == Some(true) => {
            if let Some(c) = char::from_u32(wp.0 as u32) {
                with(|s| s.edit_char(c));
            }
            redraw();
        }
        WM_SYSCHAR | WM_CHAR if with(|s| s.recording.is_some()) == Some(true) => {}
        WM_SYSKEYUP if wp.0 as u16 == VK_MENU.0 && with(|s| s.recording.is_some()) == Some(true) => {}
        WM_ACTIVATE if wp.0 & 0xFFFF == 0 => cancel_record(),
        WM_TIMER if wp.0 == T_MSG => {
            let _ = KillTimer(Some(h), T_MSG);
            with(|s| { s.msg = None; s.sure = None; });
            redraw();
        }
        WM_SETTINGCHANGE => {
            // Đổi sáng/tối của Windows khi đang để "Theo Windows"
            restyle();
            return DefWindowProcW(h, m, wp, l);
        }
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            with(|s| { s.scale = (wp.0 & 0xFFFF) as f32 / 96.0; s.painter = None; });
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            redraw();
        }
        WM_DESTROY => {
            cancel_record();
            S.with(|s| *s.borrow_mut() = None);
            app::trim_later();
        }
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engine_row_marks_what_is_not_installed() {
        let sh = ext::tests::shared("set-engine");
        let states = [State::Running, State::Stopped, State::Missing];
        let row = |on| engine_row(&sh, on, states);
        let Ctl::Choice(opts, cur) = row(true).ctl else { panic!() };
        assert_eq!(opts.iter().map(|o| (o.0, o.1.as_str())).collect::<Vec<_>>(), [
            ("arke", "Arke"), ("goz", "goz"), ("everything", &tf("{} (not installed)", &[&"Everything"])), ("off", tr("Off")),
        ]);
        assert_eq!((cur, row(true).sub.as_str()), (0, tr("Running, shown in Files")));
        for (key, at, sub) in [("goz", 1, tr("Not running, open it to use it")), ("everything", 2, tr("Not installed on this PC")), ("off", 3, tr("Uses another app's index"))] {
            sh.config.borrow_mut().set("engine", key);
            let r = row(true);
            assert!(matches!(r.ctl, Ctl::Choice(_, c) if c == at), "{key}");
            assert_eq!(r.sub, sub);
        }
        assert_eq!(row(false).sub, tr("Turned off in Extensions"));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
}
