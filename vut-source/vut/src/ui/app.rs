//! Cửa sổ launcher: trạng thái, bố cục, bàn phím và vẽ.
use super::{icons::Glyph, notewin, paint::{mix, Al, Font, Painter, R}, theme::*};
use crate::{ext::*, win::{self, clip, shell, sys, w, winman, Msg}};
use std::cell::RefCell;
use vut_core::store::{fnv, Kind, New};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const W: f32 = 780.0;
const H: f32 = 540.0;
const HEAD: f32 = 62.0;
const BODY: f32 = 106.0;
const FOOT: f32 = 44.0;
const PAD: f32 = 12.0;
const ROW: f32 = 44.0;
const HERO: f32 = 124.0;
const SECT: f32 = 32.0;
const SPLIT: f32 = 316.0;

const T_PASTE: usize = 2;
const T_CLIP: usize = 3;
const T_TOAST: usize = 4;
const T_CARET: usize = 5;
/// Vài giây sau khi ẩn: trả bộ nhớ cho Windows (mở lại ngay thì không cần).
const T_TRIM: usize = 6;
/// Chờ focus về ứng dụng rồi mới gửi phím (toàn màn hình, đổi desktop).
const T_KEYS: usize = 7;
/// Chờ app khác trả lời text đang bôi đen tối đa ngần này rồi mới hiện cửa sổ.
const SELECT_WAIT: std::time::Duration = std::time::Duration::from_millis(100);
pub const WM_SHOW: u32 = WM_APP + 2;
const WM_TRAY: u32 = WM_APP + 3;

#[derive(Clone, Copy, PartialEq)]
enum Hit { Go(Go), Row(usize), Tab(Tab), Filter, Actions, Panel(usize), Pill, Gear }

struct Panel { title: String, actions: Vec<Action>, sel: usize, confirm: bool }

/// Đang nhập alias cho `item`: ô tìm kiếm thành ô nhập, xong thì trả lại từ khoá cũ.
struct Naming { item: Item, query: String }

pub struct App {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    edit_bg: HBRUSH,
    scale: f32,
    sh: Sh,
    ext: Vec<Box<dyn Extension>>,
    tab: Tab,
    items: Vec<Item>,
    sel: usize,
    scroll: f32,
    /// Vị trí đang vẽ của thanh chọn (y, cao), đuổi theo vị trí thật.
    bar: Option<(f32, f32)>,
    detail: Option<(String, Option<Detail>)>,
    panel: Option<Panel>,
    naming: Option<Naming>,
    toast: Option<String>,
    prev: HWND,
    /// Phím tắt cửa sổ đang đăng ký: số hiệu, mã lệnh.
    win_keys: Vec<(i32, String)>,
    /// Lệnh gửi phím đang chờ `T_KEYS`.
    pending: Option<vut_core::layout::Cmd>,
    visible: bool,
    ctrl: bool,
    hits: Vec<(R, Hit)>,
    hover: Option<Hit>,
    painter: Option<Painter>,
    loader: Option<shell::Loader>,
    apps_at: i64,
    apps_busy: bool,
    /// Tới lúc này thì mỗi lần mở đều quét lại ứng dụng (vừa có thứ bị gỡ).
    apps_stale: i64,
    clip_try: u32,
    rates_try: i64,
    files_at: i64,
    files_busy: bool,
    /// Con trỏ nhập đang hiện (nhấp nháy) khi ô tìm kiếm tự vẽ ở chế độ kính.
    caret_on: bool,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Mọi truy cập trạng thái đi qua đây. Không gọi API Win32 có thể bơm message
/// (ShowWindow, SetFocus, SetWindowText…) bên trong closure.
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Xem `ui::shutdown`.
pub fn release() {
    drop(APP.take());
}

/// Bộ màu đang dùng.
pub fn current(sh: &Sh) -> &'static Theme {
    by_key(sh.config.borrow().get("theme", "auto"), sys::light_theme())
}
/// Độ đậm lớp màu phủ trên nền kính. `framed`: cửa sổ có thanh tiêu đề.
pub fn glass_alpha(sh: &Sh, framed: bool) -> f32 {
    tint_alpha(blur_mode(sh, framed), sh.config.borrow().get("glass_strength", "normal"))
}
pub fn gdi(c: u32) -> COLORREF {
    COLORREF((c & 0xFF) << 16 | (c & 0xFF00) | c >> 16)
}
/// Kiểu làm mờ theo config `glass_blur`. `framed`: cửa sổ có thanh tiêu đề.
pub fn blur_mode(sh: &Sh, framed: bool) -> Blur {
    Blur::pick(sh.config.borrow().get("glass_blur", "auto"), framed)
}

/// Bo góc, viền và thanh tiêu đề tối của Windows 11 (Windows 10 bỏ qua); bật/tắt nền kính.
pub fn dress(h: HWND, t: &Theme, blur: Blur) {
    unsafe {
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        // Để Windows vẽ đường viền ngoài cùng: chỉ nó mới khử răng cưa đúng ở góc bo
        let border = gdi(t.border);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
        let dark = BOOL::from(!t.light);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        // Kính: để DWM dùng kênh alpha của cả vùng client và làm mờ phía sau
        let e = if t.glass { -1 } else { 0 };
        let m = windows::Win32::UI::Controls::MARGINS { cxLeftWidth: e, cxRightWidth: e, cyTopHeight: e, cyBottomHeight: e };
        let _ = DwmExtendFrameIntoClientArea(h, &m);
        // 3 = DWMSBT_TRANSIENTWINDOW (Acrylic), 1 = không nền hệ thống
        let kind: i32 = if t.glass && blur == Blur::System { 3 } else { 1 };
        let system = DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(38), &kind as *const _ as _, 4).is_ok();
        // Windows 11 vẽ nền hệ thống chỉ cho cửa sổ có khung; popup cần accent policy.
        // Màu accent dạng AABBGGRR: lớp phủ mỏng theo màu nền của bộ màu.
        let tint = 0x30 << 24 | (t.bg & 0xFF) << 16 | (t.bg & 0xFF00) | (t.bg >> 16 & 0xFF);
        let state = match (t.glass, blur) {
            (false, _) => 0,
            (true, Blur::Acrylic) => 4,
            (true, Blur::Light) => 3,
            (true, Blur::System) => if system { 0 } else { 3 },
        };
        sys::accent_blur(h, state, tint);
    }
}
use windows::core::BOOL;

// ───────────────────────── Trạng thái ─────────────────────────

impl App {
    fn theme(&self) -> &'static Theme {
        current(&self.sh)
    }
    fn placeholder(&mut self) -> &'static str {
        if self.naming.is_some() { return tr("Type an alias, like gc"); }
        if self.tab == Tab::All { tr("Search apps, calculate, find notes…") } else { self.active().map_or("", |e| e.placeholder()) }
    }
    /// Vùng chọn trong ô nhập (đơn vị UTF-16).
    fn sel_range(&self) -> (usize, usize) {
        let (mut s, mut e) = (0u32, 0u32);
        unsafe { SendMessageW(self.edit, 0x00B0 /* EM_GETSEL */, Some(WPARAM(&mut s as *mut u32 as usize)), Some(LPARAM(&mut e as *mut u32 as isize))); }
        (s as usize, e as usize)
    }
    fn scan_files(&mut self) {
        if self.sh.on(FILES) && !std::mem::replace(&mut self.files_busy, true) {
            self.files_at = win::now();
            let roots = crate::ext::files::roots(&self.sh);
            std::thread::spawn(move || {
                unsafe { let _ = windows::Win32::System::Threading::SetThreadPriority(windows::Win32::System::Threading::GetCurrentThread(), windows::Win32::System::Threading::THREAD_MODE_BACKGROUND_BEGIN); }
                shell::com();
                win::send(Msg::Files(crate::ext::files::build(roots)));
            });
        }
    }
    fn active(&mut self) -> Option<&mut Box<dyn Extension>> {
        let t = self.tab;
        self.ext.iter_mut().find(|e| e.tab() == Some(t))
    }
    fn split(&mut self) -> bool {
        self.active().is_some_and(|e| e.split())
    }
    fn query(&self) -> String {
        unsafe {
            let n = GetWindowTextLengthW(self.edit) as usize;
            let mut b = vec![0u16; n + 1];
            GetWindowTextW(self.edit, &mut b);
            win::from_w(&b)
        }
    }

    fn refresh(&mut self, keep: bool) {
        if self.naming.is_some() {
            return self.redraw(); // chữ trong ô nhập đang là alias, không phải từ khoá
        }
        let raw = self.query();
        let q = Query::new(&raw);
        let key = keep.then(|| self.items.get(self.sel).map(|i| i.key.clone())).flatten();
        let old = self.sel;
        self.items = if self.tab == Tab::All { self.root(&q) } else { self.active().map(|e| e.list(&q)).unwrap_or_default() };
        let aliases = self.sh.aliases.borrow();
        if !aliases.list().is_empty() {
            for i in self.items.iter_mut().filter(|i| i.aliasable()) {
                i.alias = aliases.get(&i.key).unwrap_or_default().into();
            }
        }
        drop(aliases);
        self.sel = if keep {
            key.and_then(|k| self.items.iter().position(|i| i.key == k)).unwrap_or(old.min(self.items.len().saturating_sub(1)))
        } else {
            // Tab Ghi chú: chọn sẵn ghi chú gần nhất thay vì dòng "Ghi chú mới"
            (self.tab == Tab::Notes && q.empty() && self.items.len() > 1) as usize
        };
        self.detail = None;
        if !keep {
            self.scroll = 0.0;
            self.bar = None;
        }
        self.reveal();
        self.maybe_rates();
        self.maybe_whole();
        self.redraw();
    }

    fn root(&mut self, q: &Query) -> Vec<Item> {
        let mut v: Vec<Item> = self.ext.iter_mut().flat_map(|e| e.root(q)).collect();
        apply_aliases(&self.sh, &mut self.ext, q, &mut v);
        let u = self.sh.usage.borrow();
        let used: Vec<_> = v.iter().map(|i| u.get(&i.key)).collect();
        for (i, us) in v.iter_mut().zip(&used) {
            i.pinned = us.2;
        }
        if q.empty() {
            let mut order: Vec<usize> = (0..v.len()).filter(|i| used[*i].1 > 0 && !used[*i].2 && !v[*i].key.starts_with("sys:")).collect();
            order.sort_by_key(|i| -used[*i].1);
            order.truncate(5);
            let rank = |n: usize| -> (i32, usize) {
                if v[n].key.starts_with("sel:") { (-1, 0) }
                else if v[n].pinned { (0, 0) }
                else if let Some(p) = order.iter().position(|o| *o == n) { (1, p) }
                else if v[n].section == tr("Commands") { (2, 0) }
                else { (3, 0) }
            };
            let mut idx: Vec<usize> = (0..v.len()).collect();
            // Lệnh hệ thống chỉ hiện khi tìm, trừ khi hay dùng
            idx.retain(|n| rank(*n).0 != 2 || !v[*n].key.starts_with("sys:") || v[*n].key == "sys:pause");
            idx.sort_by_key(|n| rank(*n));
            return idx.iter().map(|n| {
                let mut i = v[*n].clone();
                match rank(*n).0 { 0 => i.section = tr("Pinned"), 1 => i.section = tr("Recently used"), _ => {} }
                i
            }).collect();
        }
        for (i, us) in v.iter_mut().zip(&used) {
            if i.score >= 0 && i.hero.is_none() {
                i.score += (us.0.min(20) * 8) as i32 + if us.2 { 40 } else { 0 };
                i.section = tr("Results");
            }
        }
        v.sort_by(|a, b| b.score.cmp(&a.score));
        v.truncate(60);
        v
    }

    /// Đang tìm trong nhóm Tệp: hỏi thêm phần mềm tìm toàn máy ở thread phụ.
    fn maybe_whole(&mut self) {
        let Some(e) = crate::ext::files::engine(&self.sh) else { return };
        if self.tab != Tab::Files || self.naming.is_some() {
            return;
        }
        let q = self.query();
        if self.sh.whole.borrow_mut().need(e, &q) {
            std::thread::spawn(move || {
                let v = win::engine::search(e, &q).unwrap_or_default();
                win::send(Msg::Whole(e, q, v));
            });
        }
    }

    /// Chỉ gọi mạng khi người dùng thực sự gõ phép đổi tiền.
    fn maybe_rates(&mut self) {
        let money = self.items.first().is_some_and(|i| i.key == "calc:rates" || i.key != "sel:calc" && i.hero.as_ref().is_some_and(|h| h.note.contains(vut_core::rates::CREDIT)));
        let now = win::now();
        if money && self.sh.rates.borrow().stale(now) && now - self.rates_try > 600 {
            self.fetch_rates();
        }
    }
    fn fetch_rates(&mut self) {
        if self.sh.rates_busy.replace(true) {
            return;
        }
        self.rates_try = win::now();
        std::thread::spawn(|| {
            use vut_core::rates::*;
            win::send(Msg::Rates(win::http::get(HOST, PATH).and_then(|j| Rates::from_json(&j, win::now()))));
        });
    }
    fn scan_apps(&mut self) {
        if self.sh.on(APPS) && !std::mem::replace(&mut self.apps_busy, true) {
            self.apps_at = win::now();
            std::thread::spawn(|| {
                shell::com();
                win::send(Msg::Apps(shell::scan_apps()));
            });
        }
    }

    /// Đọc lại danh sách gỡ được, mỗi lần mở nhóm Gỡ ứng dụng.
    fn scan_installed(&self) {
        std::thread::spawn(|| {
            shell::com();
            win::send(Msg::Installed(win::packages::scan()));
        });
    }

    // ── bố cục ──
    fn view_h(&self) -> f32 {
        H - FOOT - BODY
    }
    fn item_h(i: &Item) -> f32 {
        match &i.hero { Some(h) if h.note.is_empty() => HERO - 22.0, Some(_) => HERO, None => ROW }
    }
    /// (y đầu mục trong nội dung, có tiêu đề nhóm không) cho từng mục, và tổng chiều cao.
    fn layout(&self) -> (Vec<(f32, bool)>, f32) {
        let (mut y, mut last) = (0.0, "");
        let v = self.items.iter().map(|i| {
            let head = i.section != last && !i.section.is_empty();
            last = i.section;
            if head { y += SECT; }
            let at = y;
            y += Self::item_h(i);
            (at, head)
        }).collect();
        (v, y + 8.0)
    }
    fn reveal(&mut self) {
        let (l, total) = self.layout();
        let vh = self.view_h();
        if let Some((y, head)) = l.get(self.sel).copied() {
            let top = if head { y - SECT } else { y };
            let bot = y + Self::item_h(&self.items[self.sel]) + 6.0;
            if top < self.scroll { self.scroll = top; }
            if bot > self.scroll + vh { self.scroll = bot - vh; }
        }
        self.scroll = self.scroll.clamp(0.0, (total - vh).max(0.0));
    }
    fn select(&mut self, n: usize) {
        self.sel = n.min(self.items.len().saturating_sub(1));
        self.reveal();
        // Thanh chọn nhảy thẳng sang mục mới, không trượt
        self.bar = None;
        self.redraw();
    }
    fn redraw(&self) {
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
    }
    fn actions(&self) -> Vec<Action> {
        let Some(i) = self.items.get(self.sel) else { return vec![] };
        let mut v = (i.actions)();
        if self.tab == Tab::All && ["app:", "sys:", "cmd:"].iter().any(|p| i.key.starts_with(p)) {
            let (sh, k) = (self.sh.clone(), i.key.clone());
            v.push(act(if i.pinned { tr("Unpin") } else { tr("Pin to top") }, move |c| {
                sh.usage.borrow_mut().toggle_pin(&k);
                c.refresh();
            }).key(ctrl('P')));
        }
        if i.aliasable() {
            let k = i.key.clone();
            let a = act(if i.alias.is_empty() { tr("Set alias…") } else { tr("Change alias…") }, move |c| { c.op(Op::Alias(k.clone())); }).key(ctrl_shift('A'));
            // Hành động xoá luôn nằm cuối
            v.insert(v.iter().position(|a| a.danger).unwrap_or(v.len()), a);
        }
        v
    }
    fn say(&mut self, s: String) {
        self.toast = Some(s);
        unsafe { SetTimer(Some(self.hwnd), T_TOAST, 2600, None); }
        self.redraw();
    }
}

// ───────────────────────── Vẽ ─────────────────────────

impl App {
    fn icon(&self, p: &Painter, i: &Icon, x: f32, y: f32, t: &Theme, want: &mut Vec<String>) {
        let r = R::new(x, y, 28.0, 28.0);
        match i {
            Icon::Glyph(g, h) => {
                let c = t.hue(*h);
                p.fill(r, 8.0, c, if t.light { 0.13 } else { 0.15 });
                p.glyph(*g, x + 5.5, y + 5.5, 17.0, c);
            }
            Icon::Color(c) => {
                p.fill(r, 8.0, *c, 1.0);
                p.stroke(r, 8.0, Rgba(t.text, 0.25));
            }
            Icon::Shell(k) => match p.bitmaps.get(k) {
                Some(Some(b)) => { p.bitmap(b, r.inset(1.0, 1.0), 0.0); }
                other => {
                    if other.is_none() { want.push(k.clone()); }
                    p.fill(r, 8.0, t.dim, 0.12);
                    p.glyph(Glyph::App, x + 5.5, y + 5.5, 17.0, t.faint);
                }
            },
            Icon::Text(s) => {
                p.fill(r, 8.0, t.text, if t.light { 0.05 } else { 0.07 });
                p.text(s, R::new(x - 6.0, y - 2.0, 40.0, 32.0), Font::Mid, t.text, Al::C);
            }
            Icon::Area([x0, y0, x1, y1], h) => {
                let c = t.hue(*h);
                p.fill(r, 8.0, c, if t.light { 0.13 } else { 0.15 });
                let s = R::new(x + 5.0, y + 7.5, 18.0, 13.0);
                p.stroke(s, 2.5, Rgba(c, 0.75));
                let i = s.inset(2.0, 2.0);
                p.fill(R::new(i.x + i.w * x0, i.y + i.h * y0, i.w * (x1 - x0), i.h * (y1 - y0)), 1.0, c, 1.0);
            }
        }
    }
    /// Nền cửa sổ (đặc hoặc kính trong suốt) và kẻ vạch dưới ô tìm kiếm.
    /// Viền ngoài cùng do Windows vẽ (`dress`), đều nhau cả bốn cạnh nên không vẽ thêm viền sáng ở đây.
    fn background(&self, p: &Painter, t: &Theme) {
        if t.glass {
            let a = glass_alpha(&self.sh, false);
            p.clear(0, 0.0);
            p.fill_grad_a(R::new(0.0, 0.0, W, H), 0.0, (t.bg_top, a), (t.bg, (a + 0.10).min(0.95)), true);
            // Ánh sáng đổ từ mép trên, như mặt kính cong
            p.fill_grad_a(R::new(0.0, 0.0, W, 150.0), 0.0, (0xFFFFFF, if t.light { 0.32 } else { 0.08 }), (0xFFFFFF, 0.0), true);
        } else {
            p.fill(R::new(0.0, 0.0, W, HEAD), 0.0, t.bg_top, 1.0);
            p.fill_grad(R::new(0.0, HEAD - 1.0, W, H - HEAD + 1.0), 0.0, t.bg_top, t.bg, true);
        }
        // Bám lưới pixel để vạch luôn sắc; hai đầu thẳng hàng với vạch chân cửa sổ
        let y = (56.0 * self.scale).round() / self.scale;
        p.fill(R::new(PAD + 4.0, y, W - 2.0 * PAD - 8.0, p.px()), 0.0, t.line.0, t.line.1);
    }
    /// Ô tìm kiếm tự vẽ ở chế độ kính (ô EDIT thật nằm ngoài màn hình, vẫn nhận phím).
    fn draw_query(&mut self, p: &Painter, t: &Theme) {
        let r = R::new(58.0, 17.0, W - 82.0, 32.0);
        let q = self.query();
        let ph = self.placeholder();
        let u: Vec<u16> = q.encode_utf16().collect();
        let x_at = |i: usize| p.measure(&String::from_utf16_lossy(&u[..i.min(u.len())]), Font::Query);
        let (s, e) = self.sel_range();
        let cx = x_at(e);
        let off = (cx - (r.w - 8.0)).max(0.0);
        p.clip(r);
        let x0 = r.x + 3.0 - off; // chừa chỗ cho con trỏ đứng trước chữ đầu tiên
        if q.is_empty() {
            p.text(ph, R::new(x0, r.y, r.w - 3.0, r.h), Font::Query, t.faint, Al::L);
        } else {
            if s != e {
                let (a, b) = (x_at(s.min(e)), x_at(s.max(e)));
                p.fill(R::new(x0 + a, r.y + 4.0, b - a, r.h - 8.0), 3.0, t.accent, if t.light { 0.28 } else { 0.38 });
            }
            p.text(&q, R::new(x0, r.y, 4000.0, r.h), Font::Query, t.text, Al::L);
        }
        if self.caret_on && s == e {
            // Đầu dòng: lùi hẳn ra trước chữ. Cuối dòng: đứng sau chữ. Ở giữa: nằm giữa hai chữ.
            let dx = if e == 0 { -3.0 } else if e == u.len() { 0.6 } else { -0.8 };
            let px = |v: f32| (v * self.scale).round() / self.scale;
            p.fill(R::new(px(x0 + cx + dx), r.y + 6.0, px(1.6), r.h - 12.0), 0.0, t.accent_text(), 1.0);
        }
        p.unclip();
    }
    fn keycap(p: &Painter, s: &str, right: f32, cy: f32, fg: u32, line: Rgba) -> f32 {
        let tw = p.measure(s, Font::Label);
        let r = R::new(right - tw - 14.0, cy - 11.0, tw + 14.0, 22.0);
        p.stroke(r, 6.0, line);
        p.text(s, r, Font::Label, fg, Al::C);
        r.x
    }

    fn draw(&mut self) {
        let Some(p) = self.painter.take() else { return };
        let t = self.theme();
        let split = self.split();
        let mut hits = vec![];
        let mut want = vec![];
        let mut blob = None;
        p.begin();
        self.background(&p, t);
        p.mark(23.0, 21.0, 20.0, t.accent);
        if t.glass {
            self.draw_query(&p, t);
        }
        if let Some(n) = &self.naming {
            self.draw_naming(&p, t, n, &mut want);
            return self.finish(p, hits, want, None);
        }

        // Thanh nhóm
        let mut x = PAD + 2.0;
        for (tab, name, g) in self.sh.tabs() {
            let name = tr(name);
            let on = tab == self.tab;
            let tw = p.measure(name, Font::Small);
            let r = R::new(x, HEAD + 2.0, tw + 44.0, 30.0);
            if on {
                p.fill(r, 15.0, t.text, if t.light { 0.08 } else { 0.11 });
            } else if self.hover == Some(Hit::Tab(tab)) {
                p.fill(r, 15.0, t.text, 0.05);
            }
            p.glyph(g, r.x + 11.0, r.y + 8.0, 14.0, if on { t.accent_text() } else { t.faint });
            p.text(name, R::new(r.x + 31.0, r.y, tw + 6.0, r.h), Font::Small, if on { t.text } else { t.dim }, Al::L);
            hits.push((r, Hit::Tab(tab)));
            x = r.right() + 4.0;
        }
        if let Some(f) = self.active().and_then(|e| e.filter()) {
            let right = W - PAD - 4.0;
            let kx = Self::keycap(&p, "Ctrl T", right, HEAD + 17.0, t.faint, t.line);
            let tw = p.measure(f, Font::Small);
            let r = R::new(kx - tw - 10.0, HEAD + 2.0, right - kx + tw + 14.0, 30.0);
            p.text(f, R::new(r.x, r.y, tw + 2.0, 30.0), Font::Small, t.dim, Al::L);
            hits.push((r, Hit::Filter));
        }

        // Lịch tháng thay cho danh sách
        let month = self.active().and_then(|e| e.month());
        if let Some(m) = &month {
            let hover = match self.hover { Some(Hit::Go(g)) => Some(g), _ => None };
            let r = R::new(PAD, BODY, W - 2.0 * PAD, self.view_h());
            hits.extend(super::month::draw(&p, t, m, r, hover).into_iter().map(|(r, g)| (r, Hit::Go(g))));
        }

        // Danh sách
        let (lay, total) = if month.is_some() { (vec![], 0.0) } else { self.layout() };
        let vh = self.view_h();
        let area = R::new(PAD, BODY, if split { SPLIT } else { W - 2.0 * PAD }, vh);
        let oy = area.y - self.scroll;
        p.clip(R::new(0.0, area.y, W, area.h));
        if let Some(it) = self.items.get(self.sel).filter(|_| month.is_none()) {
            let goal = (lay[self.sel].0, Self::item_h(it));
            let (by, bh) = *self.bar.get_or_insert(goal);
            if it.hero.is_none() {
                let r = R::new(area.x, oy + by, area.w, bh);
                let a = if t.light { 0.24 } else { 0.22 };
                if t.glass { p.glass(r, 11.0, t.accent, if t.light { 0.20 } else { 0.26 }, t.light); } else { p.fill_grad(r, 11.0, mix(t.bg, t.accent, a), mix(t.bg, t.accent, a * 0.45), false); }
            }
        }
        for (n, it) in self.items.iter().enumerate().take(lay.len()) {
            let (y, head) = (oy + lay[n].0, lay[n].1);
            let h = Self::item_h(it);
            if y + h < area.y || y - SECT > area.bottom() {
                continue;
            }
            if head {
                p.text(it.section, R::new(area.x + 12.0, y - SECT + 6.0, area.w - 24.0, SECT - 8.0), Font::Label, t.faint, Al::L);
            }
            let r = R::new(area.x, y, area.w, h);
            let on = n == self.sel;
            hits.push((r, Hit::Row(n)));
            if let Some(hero) = &it.hero {
                let c = r.inset(0.0, 3.0);
                if t.glass { p.glass(c, 16.0, t.accent, if on { 0.22 } else { 0.10 }, t.light); } else { p.fill_grad(c, 16.0, mix(t.card, t.accent, if on { 0.24 } else { 0.10 }), mix(t.card, t.accent, 0.03), false); }
                p.stroke(c, 16.0, Rgba(t.accent, if on { 0.45 } else { 0.15 }));
                let tx = c.x + 22.0;
                let tw = c.w - 44.0;
                p.text(&format!("{} =", hero.expr), R::new(tx, c.y + 14.0, tw - 170.0, 22.0), Font::Body, t.dim, Al::L);
                let big = if p.measure(&hero.result, Font::Big) <= tw { Font::Big } else { Font::Mid };
                p.text(&hero.result, R::new(tx, c.y + 34.0, tw, 48.0), big, t.text, Al::L);
                p.text(&hero.note, R::new(tx, c.y + 84.0, tw, 20.0), Font::Small, t.faint, Al::L);
                if on {
                    hits.push((self.pill(&p, t, tr("Copy result"), c.right() - 14.0, c.y + 25.0), Hit::Pill));
                }
                continue;
            }
            if !on && self.hover == Some(Hit::Row(n)) {
                p.fill(r, 11.0, t.text, 0.045);
            }
            self.icon(&p, &it.icon, r.x + 10.0, r.y + 8.0, t, &mut want);
            let mut right = r.right() - 14.0;
            if self.ctrl && !split && n < 9 && self.panel.is_none() {
                right = Self::keycap(&p, &format!("{}", n + 1), right, y + ROW / 2.0, t.dim, t.line) - 8.0;
            } else if on && !split {
                if let Some(a) = (it.actions)().first() {
                    let b = self.pill(&p, t, &a.label, r.right() - 9.0, y + ROW / 2.0);
                    hits.push((b, Hit::Pill));
                    right = b.x - 10.0;
                }
            }
            if !it.tag.is_empty() {
                let tw = p.measure(&it.tag, Font::Small);
                p.text(&it.tag, R::new(right - tw, y, tw + 1.0, ROW), Font::Small, t.faint, Al::R);
                right -= tw + 14.0;
            }
            if it.pinned {
                right -= 14.0;
                p.glyph(Glyph::Pin, right, y + 15.0, 14.0, t.accent_text());
                right -= 6.0;
            }
            let tx = r.x + 50.0;
            let aw = if it.alias.is_empty() { 0.0 } else { p.measure(&it.alias, Font::Label) + 24.0 };
            let mut tw = p.measure(&it.title, Font::Title).min(right - tx - aw).max(0.0);
            p.text(&it.title, R::new(tx, y, tw + 1.0, ROW), Font::Title, t.text, Al::L);
            if aw > 0.0 {
                tw += aw;
                Self::keycap(&p, &it.alias, tx + tw, y + ROW / 2.0, t.dim, t.line);
            }
            if !it.sub.is_empty() {
                p.text(&it.sub, R::new(tx + tw + 12.0, y + 1.0, right - tx - tw - 12.0, ROW), Font::Small, t.faint, Al::L);
            }
        }
        if total > vh {
            let bh = (vh * vh / total).max(28.0);
            let by = area.y + (vh - bh) * self.scroll / (total - vh);
            p.fill(R::new(area.right() + 3.0, by, 4.0, bh), 2.0, t.text, 0.18);
        }
        p.unclip();

        if self.items.is_empty() {
            let (a, b) = self.active().map_or((tr("No results"), ""), |e| e.empty());
            let (a, b) = if self.query().trim().is_empty() || self.tab == Tab::Calc { (a, b) } else { (tr("Nothing found"), tr("Try other words, or press Tab to search another group")) };
            let cy = BODY + vh / 2.0 - 30.0;
            p.text(a, R::new(40.0, cy, W - 80.0, 26.0), Font::Title, t.text, Al::C);
            p.text(b, R::new(40.0, cy + 26.0, W - 80.0, 24.0), Font::Small, t.dim, Al::C);
        } else if split {
            blob = self.draw_detail(&p, t, R::new(area.right() + 14.0, BODY, W - PAD - area.right() - 14.0, vh - 4.0));
        }

        // Chân
        let fy = H - FOOT;
        p.fill(R::new(PAD + 4.0, fy, W - 2.0 * PAD - 8.0, 1.0), 0.0, t.line.0, t.line.1);
        let cy = fy + FOOT / 2.0;
        // Nút Cài đặt ở góc dưới bên trái, thông báo và số mục đứng bên phải nút
        let g = R::new(PAD, cy - 15.0, 34.0, 30.0);
        if self.hover == Some(Hit::Gear) {
            p.fill(g, 15.0, t.text, 0.07);
        }
        p.glyph(Glyph::Gear, g.x + 9.0, g.y + 7.0, 16.0, if self.hover == Some(Hit::Gear) { t.text } else { t.dim });
        hits.push((g, Hit::Gear));
        let left = R::new(g.right() + 8.0, fy, W - 342.0 - g.right(), FOOT);
        if let Some(s) = &self.toast {
            p.text(s, left, Font::Small, t.text, Al::L);
        } else if month.is_some() {
            p.text(tr("Arrows change day · PgUp PgDn change month"), left, Font::Small, t.faint, Al::L);
        } else if split {
            p.text(&tn(self.items.iter().filter(|i| !i.key.starts_with("cmd:")).count(), "{} item", "{} items"), left, Font::Small, t.faint, Al::L);
        }
        let mut x = W - PAD - 6.0;
        if !self.items.is_empty() {
            let k = Self::keycap(&p, "Ctrl K", x, cy, t.dim, t.line);
            let tw = p.measure(tr("Actions"), Font::Small);
            p.text(tr("Actions"), R::new(k - tw - 9.0, fy, tw + 2.0, FOOT), Font::Small, t.dim, Al::L);
            hits.push((R::new(k - tw - 14.0, fy, x - k + tw + 14.0, FOOT), Hit::Actions));
            x = k - tw - 28.0;
            if split {
                if let Some(a) = self.actions().first() {
                    let k = Self::keycap(&p, "Enter", x, cy, t.dim, t.line);
                    let tw = p.measure(&a.label, Font::Small);
                    p.text(&a.label, R::new(k - tw - 9.0, fy, tw + 2.0, FOOT), Font::Small, t.text, Al::L);
                    hits.push((R::new(k - tw - 14.0, fy, x - k + tw + 14.0, FOOT), Hit::Pill));
                    x = k - tw - 28.0;
                }
            }
        }
        let k = Self::keycap(&p, "Tab", x, cy, t.dim, t.line);
        let tw = p.measure(tr("Switch group"), Font::Small);
        p.text(tr("Switch group"), R::new(k - tw - 9.0, fy, tw + 2.0, FOOT), Font::Small, t.dim, Al::L);

        if let Some(pn) = &self.panel {
            hits.clear();
            Self::draw_panel(&p, t, pn, &mut hits);
        }
        self.finish(p, hits, want, blob);
    }

    /// Kết thúc lượt vẽ, rồi nạp icon và ảnh còn thiếu.
    fn finish(&mut self, p: Painter, hits: Vec<(R, Hit)>, want: Vec<String>, blob: Option<u64>) {
        let ok = p.end();
        self.hits = hits;
        self.painter = Some(p);
        if !ok {
            self.painter = None; // mất surface: dựng lại ở lần vẽ sau
            self.ensure_painter();
        }
        // Nạp icon và ảnh ngoài UI thread
        let px = (32.0 * self.scale) as i32;
        for k in want {
            let k2 = k.clone();
            self.load(k, Box::new(move || shell::icon(&k2, px)));
        }
        if let Some(id) = blob {
            let rd = self.sh.store.borrow().blobs();
            let max = (460.0 * self.scale) as u32;
            self.load(format!("blob:{id}"), Box::new(move || {
                let (iw, ih, px) = clip::decode(&rd.read(id)?)?;
                Some(shell::shrink(iw, ih, px, max))
            }));
        }
    }

    /// Chế độ nhập alias: kết quả đang được đặt tên, và alias có dùng được không.
    fn draw_naming(&self, p: &Painter, t: &Theme, n: &Naming, want: &mut Vec<String>) {
        let text = self.query();
        let text = text.trim();
        let it = &n.item;
        p.text(tr("Alias for"), R::new(PAD + 12.0, HEAD + 8.0, W - 2.0 * PAD, 24.0), Font::Label, t.faint, Al::L);
        let r = R::new(PAD, HEAD + 38.0, W - 2.0 * PAD, ROW);
        p.fill(r, 11.0, t.text, if t.light { 0.05 } else { 0.07 });
        self.icon(p, &it.icon, r.x + 10.0, r.y + 8.0, t, want);
        let tx = r.x + 50.0;
        let aw = if text.is_empty() { 0.0 } else { p.measure(text, Font::Label) + 24.0 };
        let tw = p.measure(&it.title, Font::Title).min(r.right() - 14.0 - tx - aw).max(0.0);
        p.text(&it.title, R::new(tx, r.y, tw + 1.0, ROW), Font::Title, t.text, Al::L);
        if aw > 0.0 {
            Self::keycap(p, text, tx + tw + aw, r.y + ROW / 2.0, t.accent_text(), t.line);
        }
        let aliases = self.sh.aliases.borrow();
        let taken = aliases.owner(text).filter(|o| o.key != it.key);
        let (s, c) = match taken {
            Some(o) => (tf("Already the alias of “{}”", &[&o.title]), t.danger),
            None if !it.alias.is_empty() && (text.is_empty() || text == it.alias) => (tr("Leave empty to remove the alias").into(), t.dim),
            None => (tr("Type the alias in the search box and this result comes first").into(), t.dim),
        };
        p.text(&s, R::new(r.x + 12.0, r.bottom() + 10.0, r.w - 24.0, 24.0), Font::Small, c, Al::L);

        let fy = H - FOOT;
        p.fill(R::new(PAD + 4.0, fy, W - 2.0 * PAD - 8.0, 1.0), 0.0, t.line.0, t.line.1);
        if let Some(s) = &self.toast {
            p.text(s, R::new(PAD + 12.0, fy, W - 300.0, FOOT), Font::Small, t.text, Al::L);
        }
        let mut x = W - PAD - 6.0;
        for (k, label) in [("Esc", tr("Cancel")), ("Enter", tr("Save"))] {
            let kx = Self::keycap(p, k, x, fy + FOOT / 2.0, t.dim, t.line);
            let tw = p.measure(label, Font::Small);
            p.text(label, R::new(kx - tw - 9.0, fy, tw + 2.0, FOOT), Font::Small, t.dim, Al::L);
            x = kx - tw - 28.0;
        }
    }

    fn pill(&self, p: &Painter, t: &Theme, label: &str, right: f32, cy: f32) -> R {
        let tw = p.measure(label, Font::Label);
        let r = R::new(right - tw - 24.0, cy - 13.0, tw + 24.0, 26.0);
        p.fill(r, 13.0, t.accent, 1.0);
        p.text(label, r, Font::Label, t.on_accent, Al::C);
        r
    }

    fn draw_detail(&mut self, p: &Painter, t: &Theme, r: R) -> Option<u64> {
        let key = self.items.get(self.sel)?.key.clone();
        if self.detail.as_ref().is_none_or(|d| d.0 != key) {
            let d = self.active().and_then(|e| e.detail(&key));
            self.detail = Some((key.clone(), d));
        }
        if t.glass { p.glass(r, 16.0, t.card, if t.light { 0.34 } else { 0.05 }, t.light); } else { p.fill(r, 16.0, t.card, 1.0); }
        p.stroke(r, 16.0, t.line);
        let Some((_, Some(d))) = &self.detail else {
            let (g, a, b) = if key == "cmd:note-new" { (Glyph::Note, tr("New note"), tr("Opens in a floating window and saves as you type")) } else { (Glyph::Info, tr("No preview"), "") };
            let cy = r.y + r.h / 2.0;
            p.glyph(g, r.x + r.w / 2.0 - 16.0, cy - 56.0, 32.0, t.faint);
            p.text(a, R::new(r.x, cy - 10.0, r.w, 24.0), Font::Title, t.text, Al::C);
            p.text(b, R::new(r.x, cy + 14.0, r.w, 22.0), Font::Small, t.dim, Al::C);
            return None;
        };
        let mh = d.meta.len() as f32 * 26.0 + 16.0;
        let top = R::new(r.x + 18.0, r.y + 16.0, r.w - 36.0, r.h - mh - 28.0);
        let mut want = None;
        match &d.preview {
            Preview::Text(s) => p.para(s, top, Font::Body, t.text),
            Preview::Code(s) => p.para(s, top, Font::Mono, t.text),
            Preview::Color(c) => {
                let b = R::new(top.x, top.y + 2.0, top.w, top.h - 8.0);
                p.fill(b, 12.0, *c, 1.0);
                p.stroke(b, 12.0, t.line);
            }
            Preview::Blob(id) => match p.bitmaps.get(&format!("blob:{id}")) {
                Some(Some(b)) => {
                    let b = p.bitmap(b, top, 8.0);
                    p.stroke(b, 8.0, t.line);
                }
                Some(None) => {}
                None => want = Some(*id),
            },

        }
        let my = r.bottom() - mh;
        p.fill(R::new(r.x + 18.0, my, r.w - 36.0, 1.0), 0.0, t.line.0, t.line.1);
        for (i, (k, v)) in d.meta.iter().enumerate() {
            let y = my + 8.0 + i as f32 * 26.0;
            p.text(k, R::new(r.x + 18.0, y, 110.0, 26.0), Font::Small, t.faint, Al::L);
            p.text(v, R::new(r.x + 118.0, y, r.w - 136.0, 26.0), Font::Small, t.text, Al::R);
        }
        want
    }

    fn draw_panel(p: &Painter, t: &Theme, pn: &Panel, hits: &mut Vec<(R, Hit)>) {
        p.fill(R::new(0.0, HEAD, W, H - HEAD), 0.0, 0x000000, if t.light { 0.10 } else { 0.35 });
        let rh = 38.0;
        let pw = if pn.confirm { 400.0 } else { 348.0 };
        // Câu hỏi dài thì xuống dòng: phải đọc được đủ tên của thứ sắp bị xoá
        let lines: f32 = pn.title.split('\n').map(|s| (p.measure(s, Font::Title) * 1.12 / (pw - 36.0)).ceil().clamp(1.0, 4.0)).sum();
        let long = pn.confirm && lines > 1.0;
        let head = if long { 36.0 + lines * 20.0 } else if pn.confirm { 64.0 } else { 38.0 };
        let (pw, ph) = (pw, head + pn.actions.len() as f32 * rh + 8.0);
        let r = if pn.confirm { R::new((W - pw) / 2.0, (H - ph) / 2.0, pw, ph) } else { R::new(W - PAD - pw, H - FOOT - ph + 4.0, pw, ph) };
        for i in 1..=8 {
            let k = i as f32;
            p.fill(R::new(r.x - k, r.y - k + 5.0, r.w + 2.0 * k, r.h + 2.0 * k), 16.0 + k, 0x000000, if t.light { 0.012 } else { 0.035 });
        }
        // Viền đều bốn cạnh ở mọi bộ màu: không dùng `glass` vì nó làm mép trên sáng hơn hẳn
        p.fill(r, 16.0, t.panel, if t.glass { 0.94 } else { 1.0 });
        p.stroke(r, 16.0, t.line);
        let f = if pn.confirm { Font::Title } else { Font::Label };
        if long {
            p.para(&pn.title, R::new(r.x + 18.0, r.y + 18.0, r.w - 36.0, head - 18.0), f, t.text);
        } else {
            p.text(&pn.title, R::new(r.x + 18.0, r.y + 2.0, r.w - 36.0, head), f, if pn.confirm { t.text } else { t.faint }, Al::L);
        }
        for (i, a) in pn.actions.iter().enumerate() {
            let b = R::new(r.x + 7.0, r.y + head + i as f32 * rh, r.w - 14.0, rh - 2.0);
            if i == pn.sel {
                p.fill(b, 10.0, if a.danger { t.danger } else { t.accent }, 0.22);
            }
            let k = match (i, a.key) {
                _ if pn.confirm => String::new(),
                (0, None) => "Enter".into(),
                (1, None) => "Ctrl Enter".into(),
                (_, Some(k)) => format!("Ctrl {}{}", if k.shift { "Shift " } else { "" }, sys::key_name(k.vk).unwrap_or_default().replace("Delete", "Del")),
                _ => String::new(),
            };
            let kx = if k.is_empty() { b.right() - 6.0 } else { Self::keycap(p, &k, b.right() - 8.0, b.y + b.h / 2.0, t.dim, t.line) };
            p.text(&a.label, R::new(b.x + 12.0, b.y, kx - b.x - 20.0, b.h), Font::Body, if a.danger { t.danger } else { t.text }, Al::L);
            hits.push((b, Hit::Panel(i)));
        }
    }

    fn load(&mut self, key: String, j: shell::Job) {
        if let Some(p) = &mut self.painter {
            p.bitmaps.insert(key.clone(), None);
        }
        self.loader.get_or_insert_with(shell::Loader::new).load(key, j);
    }
    fn ensure_painter(&mut self) {
        let (pw, ph) = ((W * self.scale).round() as i32, (H * self.scale).round() as i32);
        let glass = self.theme().glass;
        if self.painter.as_ref().is_none_or(|p| p.pw != pw || p.ph != ph || p.alpha != glass) {
            self.painter = Painter::new(pw, ph, self.scale, glass).ok();
        }
    }
}

// ───────────────────────── Cửa sổ ─────────────────────────

pub fn create(sh: Sh) -> windows::core::Result<HWND> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let cls = w("VutLauncher");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW | CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, PCWSTR(cls.as_ptr()), PCWSTR(w("Vụt").as_ptr()), WS_POPUP | WS_CLIPCHILDREN, 0, 0, 100, 100, None, None, Some(inst), None)?;
        let edit = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(w("EDIT").as_ptr()), None, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 10, 10, Some(hwnd), None, Some(inst), None)?;
        limit(edit, QUERY_MAX);
        let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
        let ext = registry(&sh);
        let mut a = App {
            hwnd, edit, font: HFONT::default(), edit_bg: HBRUSH::default(), scale: 0.0, sh, ext, tab: Tab::All, items: vec![], sel: 0, scroll: 0.0,
            bar: None, detail: None, panel: None, naming: None, toast: None, prev: HWND::default(), win_keys: vec![], pending: None, visible: false, ctrl: false,
            hits: vec![], hover: None, painter: None, loader: None, apps_at: 0, apps_busy: false, apps_stale: 0, clip_try: 0, rates_try: 0, files_at: 0, files_busy: false, caret_on: true,
        };
        win::set_main(hwnd); // phải có trước khi thread phụ gửi kết quả về
        a.scan_apps();
        super::paint::warm();
        APP.with(|c| *c.borrow_mut() = Some(a));
        let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(hwnd);
        tray(true);
        hotkeys();
        Ok(hwnd)
    }
}

/// Bỏ đăng ký hotkey trong lúc ghi phím mới.
pub fn unregister_hotkeys() {
    let Some((hwnd, wins)) = with(|a| (a.hwnd, std::mem::take(&mut a.win_keys))) else { return };
    for i in (1..=3).chain(wins.into_iter().map(|w| w.0)) {
        unsafe { let _ = UnregisterHotKey(Some(hwnd), i); }
    }
}

/// Đăng ký lại toàn bộ hotkey theo config.
pub fn hotkeys() {
    unregister_hotkeys();
    let Some((hwnd, sh)) = with(|a| (a.hwnd, a.sh.clone())) else { return };
    let reg = |i: usize, s: &str| unsafe {
        sys::parse_hotkey(s).is_some_and(|(m, vk)| RegisterHotKey(Some(hwnd), i as i32 + 1, m | MOD_NOREPEAT, vk as u32).is_ok())
    };
    let mut fail = vec![];
    for (i, (key, _, def)) in settings::HOTKEYS.into_iter().enumerate() {
        let (cur, explicit) = { let c = sh.config.borrow(); (c.get(key, def).to_string(), c.has(key)) };
        if cur == "off" || !settings::hotkey_on(&sh, key) || reg(i, &cur) {
            continue;
        }
        // Alt+Space hay bị Raycast/PowerToys giữ: tự lùi sang phím khác ở lần đầu.
        if key == "hotkey" && !explicit && reg(i, "Ctrl+Alt+Space") {
            sh.config.borrow_mut().set(key, "Ctrl+Alt+Space");
            balloon(tr("Vụt opens with Ctrl+Alt+Space"), tr("Another app is using Alt+Space. You can change this in Settings."));
            continue;
        }
        fail.push(key.to_string());
    }
    let mut wins = vec![];
    if sh.on(WINDOWS) {
        for (n, id) in arrange::ids(&sh).into_iter().enumerate() {
            let Some(k) = arrange::combo(&sh, &id) else { continue };
            let i = settings::HOTKEYS.len() + n;
            if reg(i, &k) { wins.push((i as i32 + 1, id)) } else { fail.push(arrange::hotkey(&id)) }
        }
    }
    with(|a| a.win_keys = wins);
    *sh.hotkey_fail.borrow_mut() = fail;
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
    unsafe {
        d.hIcon = GetModuleHandleW(None).and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _))).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
    }
    d.uCallbackMessage = WM_TRAY;
    put_str(&mut d.szTip, "Vụt");
    d
}
fn put_str(to: &mut [u16], s: &str) {
    let n = to.len() - 1;
    s.encode_utf16().take(n).zip(to).for_each(|(c, t)| *t = c);
}
fn tray(on: bool) {
    let mut d = tray_data(win::main_hwnd());
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    unsafe { let _ = Shell_NotifyIconW(if on { NIM_ADD } else { NIM_DELETE }, &d); }
}
fn balloon(title: &str, text: &str) {
    let mut d = tray_data(win::main_hwnd());
    d.uFlags = NIF_INFO;
    put_str(&mut d.szInfoTitle, title);
    put_str(&mut d.szInfo, text);
    d.dwInfoFlags = NIIF_NONE;
    unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &d); }
}
fn tray_menu(hwnd: HWND) {
    let Some(sh) = with(|a| a.sh.clone()) else { return };
    let paused = sh.config.borrow().flag("clip_paused", false);
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let add = |id: usize, s: &str| { let _ = AppendMenuW(m, MF_STRING, id, PCWSTR(w(s).as_ptr())); };
        add(1, tr("Open Vụt"));
        if sh.on(NOTES) {
            add(2, tr("All notes"));
        }
        if sh.on(CLIP) {
            add(3, if paused { tr("Resume clipboard recording") } else { tr("Pause clipboard recording") });
        }
        add(4, tr("Settings"));
        add(6, tr("User guide"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        add(5, tr("Quit"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None).0;
        let _ = DestroyMenu(m);
        match id {
            1 => show(Tab::All),
            2 => show(Tab::Notes),
            3 => sh.config.borrow_mut().set("clip_paused", if paused { "0" } else { "1" }),
            4 => super::setwin::open(&sh),
            6 => exec(vec![Op::Guide]),
            5 => exec(vec![Op::Quit]),
            _ => {}
        }
    }
}

pub fn show(tab: Tab) {
    if tab == Tab::Settings {
        if let Some(sh) = with(|a| a.sh.clone()) { super::setwin::open(&sh); }
        return;
    }
    let tab = if with(|a| a.sh.tab_on(tab)) == Some(false) { Tab::All } else { tab };
    let t0 = std::time::Instant::now();
    // Phải đọc trước khi cửa sổ Vụt chiếm focus
    let want = with(|a| !a.visible && tab == Tab::All && a.sh.on(SELECTION)).unwrap_or(false);
    let selection = if want { win::select::capture(SELECT_WAIT) } else { None };
    let ts = t0.elapsed();
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let wa = mi.rcWork;
        // Màn hình thấp: thu nhỏ để không tràn
        let scale = (dx as f32 / 96.0).min((wa.bottom - wa.top) as f32 / (H + 20.0));
        let Some((hwnd, edit, theme, blur)) = with(|a| {
            if !a.visible {
                a.prev = GetForegroundWindow();
                *a.sh.selection.borrow_mut() = selection;
            }
            a.visible = true;
            a.tab = tab;
            a.panel = None;
            a.naming = None;
            a.toast = None;
            a.hover = None;
            a.ctrl = false;
            if win::now() - a.files_at > 900 {
                a.scan_files();
            }
            if win::now() - a.apps_at > 600 || win::now() < a.apps_stale {
                a.scan_apps();
            }
            if (a.scale - scale).abs() > 0.001 {
                a.scale = scale;
                a.painter = None;
            }
            (a.hwnd, a.edit, a.theme(), blur_mode(&a.sh, false))
        }) else { return };
        set_font(edit, scale);
        let (pw, ph) = ((W * scale).round() as i32, (H * scale).round() as i32);
        let x = wa.left + (wa.right - wa.left - pw) / 2;
        let y = wa.top + ((wa.bottom - wa.top - ph) as f32 * 0.38) as i32;
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE);
        place_edit(edit, scale, theme.glass);
        dress(hwnd, theme, blur);
        limit(edit, QUERY_MAX);
        let _ = SetWindowTextW(edit, None);
        let t1 = t0.elapsed();
        with(|a| {
            a.ensure_painter();
            a.apply_theme();
            a.refresh(false);
            a.draw(); // vẽ xong mới hiện, không chớp khung trống
        });
        let t2 = t0.elapsed();
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(edit));
        let _ = UpdateWindow(hwnd);
        if theme.glass {
            SetTimer(Some(hwnd), T_CARET, 530, None);
        }
        with(|a| if a.sh.config.borrow().flag("trace", false) {
            let l = format!("select {ts:?}  prepare {:?}  draw {:?}  show {:?}\n", t1 - ts, t2 - t1, t0.elapsed() - t2);
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(a.sh.data.join("trace.log")).and_then(|mut f| std::io::Write::write_all(&mut f, l.as_bytes()));
        });
    }
}

/// Ô EDIT thật: hiện ở đầu cửa sổ, hoặc đẩy ra ngoài khi ô tìm kiếm được tự vẽ trên nền kính.
fn place_edit(edit: HWND, scale: f32, glass: bool) {
    let s = |v: f32| (v * scale).round() as i32;
    let x = if glass { -s(W) - 4000 } else { s(58.0) };
    unsafe { let _ = SetWindowPos(edit, None, x, s(17.0), s(W - 82.0), s(32.0), SWP_NOZORDER | SWP_NOACTIVATE); }
}

/// Áp lại bộ màu sau khi đổi cài đặt.
pub fn restyle() {
    let Some((hwnd, edit, scale, t, vis, blur)) = with(|a| { a.apply_theme(); (a.hwnd, a.edit, a.scale, a.theme(), a.visible, blur_mode(&a.sh, false)) }) else { return };
    unsafe {
        dress(hwnd, t, blur);
        place_edit(edit, scale, t.glass);
        if vis && t.glass { SetTimer(Some(hwnd), T_CARET, 530, None); } else { let _ = KillTimer(Some(hwnd), T_CARET); }
    }
    with(|a| { if a.visible { a.ensure_painter(); a.refresh(true); } });
}

/// Quét lại chỉ mục file (sau khi đổi thư mục).
pub fn rescan_files() {
    with(|a| { a.files_busy = false; a.scan_files(); });
}

/// Bật/tắt tiện ích trong Cài đặt: dựng lại danh sách extension, phím tắt và dữ liệu nền.
pub fn reload_addons() {
    let Some(sh) = with(|a| {
        a.ext = registry(&a.sh);
        if !a.sh.tab_on(a.tab) { a.tab = Tab::All; }
        if !a.sh.on(FILES) { *a.sh.files.borrow_mut() = Vec::new(); } else if a.sh.files.borrow().is_empty() { a.scan_files(); }
        if !a.sh.on(APPS) { *a.sh.apps.borrow_mut() = Vec::new(); } else if a.sh.apps.borrow().is_empty() { a.scan_apps(); }
        if a.visible { a.refresh(false); }
        a.sh.clone()
    }) else { return };
    if !sh.on(NOTES) {
        notewin::close(); // tự lưu trước khi đóng
    }
    hotkeys();
}

fn set_font(edit: HWND, scale: f32) {
    unsafe {
        let f = CreateFontW(-(20.0 * scale).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, PCWSTR(w("Segoe UI").as_ptr()));
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
        if let Some(old) = with(|a| std::mem::replace(&mut a.font, f)) {
            let _ = DeleteObject(old.into());
        }
    }
}

impl App {
    fn apply_theme(&mut self) {
        let t = self.theme();
        unsafe {
            let _ = DeleteObject(self.edit_bg.into());
            self.edit_bg = CreateSolidBrush(gdi(t.bg_top));
            let _ = InvalidateRect(Some(self.edit), None, true);
        }
    }
}

pub fn hide() {
    let Some((hwnd, was)) = with(|a| (a.hwnd, std::mem::replace(&mut a.visible, false))) else { return };
    if !was {
        return;
    }
    unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
    with(|a| {
        // Trả lại mọi thứ chỉ cần khi đang mở.
        a.painter = None;
        a.loader = None;
        a.items = Vec::new();
        a.hits = Vec::new();
        a.detail = None;
        a.panel = None;
        a.naming = None;
        *a.sh.selection.borrow_mut() = None;
        a.ext.iter_mut().for_each(|e| e.on_hide());
        unsafe {
            let _ = KillTimer(Some(hwnd), T_TOAST);
            let _ = KillTimer(Some(hwnd), T_CARET);
            SetTimer(Some(hwnd), T_TRIM, 5000, None);
        }
    });
}

const QUERY_MAX: usize = 400;
/// Số ký tự tối đa gõ được vào ô nhập.
fn limit(edit: HWND, n: usize) {
    unsafe { SendMessageW(edit, 0x00C5 /* EM_LIMITTEXT */, Some(WPARAM(n)), None); }
}

/// Chuyển ô tìm kiếm thành ô nhập alias cho kết quả `key`.
fn start_naming(key: &str) {
    let Some((edit, cur)) = with(|a| {
        let item = a.items.iter().find(|i| i.key == key)?.clone();
        let cur = item.alias.clone();
        a.naming = Some(Naming { item, query: a.query() });
        a.toast = None;
        Some((a.edit, cur))
    }).flatten() else { return };
    limit(edit, vut_core::alias::MAX);
    set_query(&cur);
    unsafe {
        SendMessageW(edit, 0x00B1 /* EM_SETSEL */, Some(WPARAM(0)), Some(LPARAM(-1)));
        let _ = InvalidateRect(Some(edit), None, true);
    }
    with(|a| a.redraw());
}
/// Thôi nhập alias: trả lại từ khoá cũ và chọn lại đúng kết quả đó.
fn stop_naming() {
    let Some((edit, n)) = with(|a| a.naming.take().map(|n| (a.edit, n))).flatten() else { return };
    limit(edit, QUERY_MAX);
    set_query(&n.query);
    unsafe { let _ = InvalidateRect(Some(edit), None, true); }
    with(|a| {
        a.refresh(false);
        if let Some(i) = a.items.iter().position(|i| i.key == n.item.key) { a.select(i); }
    });
}
fn save_alias() {
    let Some((sh, item, text)) = with(|a| a.naming.as_ref().map(|n| (a.sh.clone(), n.item.clone(), a.query()))).flatten() else { return };
    let text = text.trim();
    let r = sh.aliases.borrow_mut().set(&item.key, &item.title, text);
    match r {
        Ok(()) => {
            stop_naming();
            if !text.is_empty() {
                with(|a| a.say(tf("Alias “{}” set for {}", &[&text, &item.title])));
            } else if !item.alias.is_empty() {
                with(|a| a.say(tr("Alias removed").into()));
            }
            super::setwin::redraw();
        }
        Err(vut_core::alias::Error::Taken(_)) => {} // đã báo ngay dưới kết quả
        Err(vut_core::alias::Error::Write) => { with(|a| a.say(tr("Couldn't save this setting").into())); }
    }
}

fn set_query(s: &str) {
    if let Some(e) = with(|a| a.edit) {
        unsafe {
            let _ = SetWindowTextW(e, PCWSTR(w(s).as_ptr()));
            SendMessageW(e, 0x00B1 /* EM_SETSEL */, Some(WPARAM(0x7FFFFFFF)), Some(LPARAM(0x7FFFFFFF)));
        }
    }
}
fn set_tab(t: Tab) {
    with(|a| {
        a.tab = t;
        a.panel = None;
        if t == Tab::Uninstall { a.scan_installed(); }
        a.refresh(false);
        unsafe { let _ = InvalidateRect(Some(a.edit), None, true); }
    });
}

fn run(a: Action) {
    let mut cx = Cx::default();
    (a.run)(&mut cx);
    exec(cx.ops);
}
/// Chạy hành động thứ n của mục đang chọn.
fn run_nth(n: usize) {
    let a = with(|a| {
        let v = a.actions();
        if let Some(i) = a.items.get(a.sel).filter(|_| n == 0 && a.tab == Tab::All) {
            if ["app:", "sys:", "cmd:"].iter().any(|p| i.key.starts_with(p)) {
                a.sh.usage.borrow_mut().hit(&i.key);
            }
        }
        v.into_iter().nth(n)
    }).flatten();
    if let Some(a) = a {
        run(a);
    }
}

/// Dời cửa sổ đang dùng (gọi từ phím tắt) hoặc cửa sổ dùng ngay trước khi mở Vụt.
fn window(id: &str) {
    let Some((hwnd, sh, prev, open)) = with(|a| (a.hwnd, a.sh.clone(), a.prev, a.visible)) else { return };
    let Some(what) = arrange::act_of(&sh, id) else { return };
    let h = winman::pick(if open { prev } else { unsafe { GetForegroundWindow() } });
    let back = || {
        if open {
            if let Some(h) = h { unsafe { let _ = SetForegroundWindow(h); } }
            hide();
        }
    };
    if let winman::Act::Cmd(c) = what {
        if c.sends_keys() {
            back();
            if open {
                with(|a| a.pending = Some(c));
                unsafe { SetTimer(Some(hwnd), T_KEYS, 60, None); }
            } else {
                winman::press(c);
            }
            return;
        }
    }
    match h.ok_or(winman::Fail::None).and_then(|h| winman::run(h, &what, arrange::opts(&sh))) {
        Ok(()) => back(),
        Err(f) => { with(|a| if a.visible { a.say(arrange::why(f).into()) }); }
    }
}

pub fn exec(ops: Vec<Op>) {
    let Some((hwnd, sh)) = with(|a| (a.hwnd, a.sh.clone())) else { return };
    for o in ops {
        match o {
            Op::Hide => hide(),
            Op::Copy(c) => {
                if !clip::write(hwnd, &c) {
                    with(|a| a.say(tr("Another app is holding the clipboard, try again").into()));
                }
            }
            Op::Paste(c) => {
                if !clip::write(hwnd, &c) {
                    with(|a| a.say(tr("Another app is holding the clipboard, try again").into()));
                    continue;
                }
                let prev = with(|a| a.prev).unwrap_or_default();
                unsafe {
                    let _ = SetForegroundWindow(prev);
                    hide();
                    SetTimer(Some(hwnd), T_PASTE, 60, None);
                }
            }
            Op::Refresh => { with(|a| if a.visible { a.refresh(true) }); }
            Op::Tab(t) => set_tab(t),
            Op::Query(s) => set_query(&s),
            Op::Alias(k) => start_naming(&k),
            Op::Toast(s) => { with(|a| a.say(s)); }
            Op::Confirm(title, label, f) => {
                with(|a| {
                    a.panel = Some(Panel { title, sel: 1, confirm: true, actions: vec![Action { label, key: None, danger: true, run: f }, act(tr("Cancel"), |_| {})] });
                    a.redraw();
                });
            }
            Op::Note(p, body) => {
                hide();
                notewin::open(&sh, p, &body);
            }
            Op::Reconfigure => {
                {
                    let c = sh.config.borrow();
                    let mut s = sh.store.borrow_mut();
                    s.max = c.int("clip_max", 500).max(1) as usize;
                    s.days = c.int("clip_days", 30);
                    s.prune(win::now());
                }
                vut_core::i18n::set(sh.config.borrow().get("lang", "en"));
                hotkeys();
                restyle();
            }
            Op::RescanApps => { with(|a| a.apps_stale = win::now() + 900); }
            Op::FetchRates => { with(|a| { a.fetch_rates(); a.refresh(true); }); }
            Op::Settings => {
                hide();
                super::setwin::open(&sh);
            }
            Op::Guide => {
                hide();
                super::setwin::open_at(&sh, Some(super::setwin::GUIDE));
            }
            Op::Extensions => {
                hide();
                super::setwin::open_at(&sh, Some(super::setwin::EXTENSIONS));
            }
            Op::Aliases => {
                hide();
                super::setwin::open_at(&sh, Some(super::setwin::ALIASES));
            }
            Op::Window(id) => window(&id),
            Op::Windows => {
                hide();
                super::setwin::open_at(&sh, Some(super::setwin::WINDOWS));
            }
            Op::Quit => {
                notewin::close();
                tray(false);
                unsafe { PostQuitMessage(0) };
            }
        }
    }
}

// ───────────────────────── Bàn phím & chuột ─────────────────────────

/// Chuyển ngày trên lịch tháng. false = không đang xem lịch tháng.
fn go(to: Go) -> bool {
    with(|a| {
        let Some(e) = a.active() else { return false };
        if e.month().is_none() {
            return false;
        }
        e.go(to);
        a.refresh(true);
        true
    }) == Some(true)
}

/// true = đã xử lý, không đưa cho ô nhập.
fn key(vk: VIRTUAL_KEY) -> bool {
    let (c, s) = (sys::down(VK_CONTROL), sys::down(VK_SHIFT));
    if vk == VK_CONTROL {
        with(|a| if !a.ctrl { a.ctrl = true; a.redraw(); });
        return false;
    }
    if with(|a| a.naming.is_some()) == Some(true) {
        match vk {
            VK_ESCAPE => stop_naming(),
            VK_RETURN => save_alias(),
            // Phím sửa chữ: để ô nhập tự lo
            VK_C | VK_V | VK_X | VK_Z if c => return false,
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_DELETE => return false,
            VK_A if c => unsafe { if let Some(e) = with(|a| a.edit) { SendMessageW(e, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1))); } },
            VK_BACK if c => set_query(""),
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_TAB => {}
            _ => return c,
        }
        return true;
    }
    let panel = with(|a| a.panel.is_some()) == Some(true);
    if !panel && !c && !s {
        // Đang có chữ thì ← → Home để sửa chữ
        let empty = with(|a| a.query().is_empty()) == Some(true);
        let to = match vk {
            VK_UP => Some(Go::Days(-7)),
            VK_DOWN => Some(Go::Days(7)),
            VK_PRIOR => Some(Go::Months(-1)),
            VK_NEXT => Some(Go::Months(1)),
            VK_LEFT if empty => Some(Go::Days(-1)),
            VK_RIGHT if empty => Some(Go::Days(1)),
            VK_HOME if empty => Some(Go::Today),
            _ => None,
        };
        if to.is_some_and(go) {
            return true;
        }
    }
    match vk {
        VK_ESCAPE => {
            if panel {
                with(|a| { a.panel = None; a.redraw(); });
            } else if with(|a| a.tab) == Some(Tab::All) {
                hide();
            } else {
                set_tab(Tab::All);
            }
        }
        VK_UP | VK_DOWN => {
            let d = if vk == VK_UP { -1isize } else { 1 };
            with(|a| {
                let step = |i: usize, n: usize| (i as isize + d).rem_euclid(n.max(1) as isize) as usize;
                if let Some(p) = &mut a.panel {
                    p.sel = step(p.sel, p.actions.len());
                    a.redraw();
                } else {
                    let n = step(a.sel, a.items.len());
                    a.select(n);
                }
            });
        }
        VK_PRIOR | VK_NEXT if !panel => {
            with(|a| {
                let page = (a.view_h() / ROW) as usize - 1;
                a.select(if vk == VK_PRIOR { a.sel.saturating_sub(page) } else { a.sel + page });
            });
        }
        VK_RETURN => {
            if panel {
                panel_run(None);
            } else {
                run_nth(c as usize);
            }
        }
        VK_TAB => {
            let Some(t) = with(|a| a.tab) else { return true };
            let tabs = with(|a| a.sh.tabs()).unwrap_or_default();
            let i = tabs.iter().position(|x| x.0 == t);
            let n = tabs.len();
            set_tab(tabs[match i { None => 0, Some(i) if s => (i + n - 1) % n, Some(i) => (i + 1) % n }].0);
        }
        VK_K if c => {
            with(|a| {
                a.panel = match a.panel {
                    Some(_) => None,
                    None => a.items.get(a.sel).map(|i| i.title.clone()).map(|title| Panel { title, actions: a.actions(), sel: 0, confirm: false }),
                };
                a.redraw();
            });
        }
        VK_T if c && !panel => {
            with(|a| {
                if let Some(e) = a.active() { e.next_filter(); }
                a.refresh(false);
            });
        }
        VK_OEM_COMMA if c => exec(vec![Op::Settings]),
        VK_A if c && !s => {
            if let Some(e) = with(|a| a.edit) {
                unsafe { SendMessageW(e, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1))); }
            }
        }
        VK_BACK if c => {
            // xoá cả từ
            let q = with(|a| a.query()).unwrap_or_default();
            let t = q.trim_end();
            set_query(&t[..t.rfind(' ').map_or(0, |i| i + 1)]);
        }
        VK_BACK if !panel && with(|a| a.tab != Tab::All && a.query().is_empty()) == Some(true) => set_tab(Tab::All),
        _ if c && !s && (0x31..=0x39).contains(&vk.0) && !panel => {
            let n = (vk.0 - 0x31) as usize;
            if with(|a| { let ok = n < a.items.len(); if ok { a.sel = n; } ok }) == Some(true) {
                run_nth(0);
            }
        }
        _ if c => {
            // Ctrl+Del/C/X/V… của ô nhập chỉ nhường khi không trùng phím của hành động
            let k = Key { ctrl: true, shift: s, vk: vk.0 };
            let a = with(|a| a.panel.as_ref().map_or_else(|| a.actions(), |p| p.actions.clone()).into_iter().find(|x| x.key == Some(k))).flatten();
            match a {
                Some(a) => {
                    with(|a| a.panel = None);
                    run(a);
                }
                None => return panel,
            }
        }
        _ => return panel,
    }
    true
}

fn panel_run(n: Option<usize>) {
    let a = with(|a| {
        let p = a.panel.take();
        a.redraw();
        p.and_then(|p| p.actions.into_iter().nth(n.unwrap_or(p.sel)))
    }).flatten();
    if let Some(a) = a {
        run(a);
    }
}

fn hit(l: LPARAM) -> Option<Hit> {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as f32, (l.0 >> 16 & 0xFFFF) as i16 as f32);
    with(|a| {
        let (x, y) = (x / a.scale, y / a.scale);
        a.hits.iter().rev().find(|(r, h)| r.has(x, y) && (!matches!(h, Hit::Row(_)) || (BODY..H - FOOT).contains(&y))).map(|h| h.1)
    }).flatten()
}

fn click(l: LPARAM) {
    let panel = with(|a| a.panel.is_some()) == Some(true);
    match hit(l) {
        Some(Hit::Panel(n)) => panel_run(Some(n)),
        _ if panel => { with(|a| { a.panel = None; a.redraw(); }); }
        Some(Hit::Row(n)) => {
            // Bấm lần nữa vào mục đang chọn thì chạy
            if with(|a| a.sel == n) == Some(true) { run_nth(0) } else { with(|a| a.select(n)); }
        }
        Some(Hit::Go(g)) => { go(g); }
        Some(Hit::Tab(t)) => set_tab(t),
        Some(Hit::Filter) => { key_filter(); }
        Some(Hit::Actions) => {
            with(|a| {
                let title = a.items.get(a.sel).map_or(String::new(), |i| i.title.clone());
                a.panel = Some(Panel { title, actions: a.actions(), sel: 0, confirm: false });
                a.redraw();
            });
        }
        Some(Hit::Pill) => run_nth(0),
        Some(Hit::Gear) => exec(vec![Op::Settings]),
        None => {}
    }
}
fn key_filter() {
    with(|a| {
        if let Some(e) = a.active() { e.next_filter(); }
        a.refresh(false);
    });
}

unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if m == WM_KEYDOWN && key(VIRTUAL_KEY(wp.0 as u16)) {
                return LRESULT(0);
            }
        }
        // Nhả Alt sau hotkey Alt+Space: không để Windows kích hoạt menu
        WM_SYSKEYUP if wp.0 as u16 == VK_MENU.0 => return LRESULT(0),
        WM_KEYUP if wp.0 as u16 == VK_CONTROL.0 => {
            with(|a| { a.ctrl = false; a.redraw(); });
        }
        // Ký tự điều khiển (Enter, Esc, Tab, Ctrl+chữ) làm EDIT kêu bíp; giữ lại copy/cut/paste/undo/backspace.
        WM_CHAR if wp.0 < 32 && ![3, 8, 22, 24, 26].contains(&wp.0) => return LRESULT(0),
        WM_CHAR if wp.0 == 127 => return LRESULT(0),
        WM_CHAR | WM_SYSCHAR if with(|a| a.panel.is_some()) == Some(true) => return LRESULT(0),
        WM_PAINT => {
            let r = DefSubclassProc(h, m, wp, l);
            if GetWindowTextLengthW(h) == 0 {
                if let Some((font, s, c, scale)) = with(|a| {
                    let s = a.placeholder();
                    (a.font, s, a.theme().faint, a.scale)
                }) {
                    // Con trỏ nhập đứng ngay sau lề trái của ô: gợi ý phải bắt đầu sau con trỏ, không thì bị đè
                    let margin = (SendMessageW(h, 0x00D4 /* EM_GETMARGINS */, None, None).0 & 0xFFFF) as i32;
                    let mut caret = 1u32;
                    let _ = SystemParametersInfoW(SPI_GETCARETWIDTH, 0, Some(&mut caret as *mut u32 as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
                    let x = margin + caret as i32 + (2.0 * scale).round() as i32;
                    let dc = GetDC(Some(h));
                    let old = SelectObject(dc, font.into());
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, gdi(c));
                    let u: Vec<u16> = s.encode_utf16().collect();
                    let _ = TextOutW(dc, x, 0, &u);
                    SelectObject(dc, old);
                    ReleaseDC(Some(h), dc);
                }
            }
            return r;
        }
        _ => {}
    }
    let r = DefSubclassProc(h, m, wp, l);
    // Ô tìm kiếm tự vẽ: con trỏ và vùng chọn đổi theo phím
    if matches!(m, WM_KEYDOWN | WM_CHAR | WM_KEYUP) {
        with(|a| if a.visible && a.theme().glass { a.caret_on = true; a.redraw(); });
    }
    r
}

fn on_clipboard() {
    let Some((hwnd, sh)) = with(|a| (a.hwnd, a.sh.clone())) else { return };
    if !sh.on(CLIP) || sh.config.borrow().flag("clip_paused", false) {
        return;
    }
    match clip::read(hwnd, &sh.clip_ignored()) {
        clip::Read::Busy => {
            with(|a| {
                a.clip_try += 1;
                if a.clip_try <= 6 {
                    unsafe { SetTimer(Some(hwnd), T_CLIP, 60, None); }
                }
            });
            return;
        }
        clip::Read::Text(t, src) => {
            let t = t.replace("\r\n", "\n");
            sh.store.borrow_mut().add(New { kind: Kind::Text, text: &t, source: &src, blob: None, hash: fnv(t.as_bytes()), size: t.len() as u64 }, win::now());
        }
        clip::Read::Files(f, src) => {
            let t = f.join("\n");
            sh.store.borrow_mut().add(New { kind: Kind::Files, text: &t, source: &src, blob: None, hash: fnv(t.as_bytes()), size: t.len() as u64 }, win::now());
        }
        _ => {}
    }
    with(|a| {
        a.clip_try = 0;
        if a.visible && a.tab == Tab::Clip { a.refresh(true); }
    });
}

fn wake() {
    for m in win::drain() {
        with(|a| match m {
            Msg::Pix(k, p) => {
                if let Some(pt) = &mut a.painter {
                    pt.put_bitmap(k, p);
                    a.redraw();
                }
            }
            Msg::Rates(r) => {
                a.sh.rates_busy.set(false);
                match r {
                    Some(r) => {
                        let _ = vut_core::config::write_atomic(&a.sh.data.join("rates.txt"), r.to_text().as_bytes());
                        *a.sh.rates.borrow_mut() = r;
                    }
                    None if a.visible => a.say(tr("Couldn't load exchange rates, check your connection").into()),
                    None => {}
                }
                if a.visible { a.refresh(true); }
            }
            Msg::Files(v) => {
                a.files_busy = false;
                // Bị tắt trong lúc đang quét: bỏ kết quả
                *a.sh.files.borrow_mut() = if a.sh.on(FILES) { v } else { Vec::new() };
                if a.visible && matches!(a.tab, Tab::All | Tab::Files) { a.refresh(true); }
                // Chỉ mục cũ vừa được giải phóng: dọn luôn nếu đang ẩn
                if !a.visible { unsafe { SetTimer(Some(a.hwnd), T_TRIM, 5000, None); } }
            }
            Msg::Whole(e, q, v) => {
                let shown = a.visible && a.tab == Tab::Files;
                let mut r = a.sh.whole.borrow_mut();
                let same = r.hits.is_empty() && v.is_empty();
                r.done(e, q, v);
                if !shown { r.clear(); }
                drop(r);
                // Chữ có thể đã đổi trong lúc chờ: `refresh` hỏi tiếp
                if shown { if same { a.maybe_whole(); } else { a.refresh(true); } }
            }
            Msg::Apps(v) => {
                a.apps_busy = false;
                *a.sh.apps.borrow_mut() = if a.sh.on(APPS) { v } else { Vec::new() };
                if a.visible && a.tab == Tab::All { a.refresh(true); }
            }
            Msg::Installed(v) => {
                if a.visible && a.tab == Tab::Uninstall {
                    *a.sh.installed.borrow_mut() = Some(v);
                    a.refresh(true);
                }
            }
            Msg::Removed(name, ok) => {
                a.scan_apps();
                if a.visible {
                    a.say(if ok { tf("Uninstalled {}", &[&name]) } else { tf("Couldn't uninstall {}", &[&name]) });
                    if a.tab == Tab::Uninstall { a.scan_installed(); }
                }
            }
            Msg::Selection(id, s) => {
                if a.visible && win::select::latest(id) {
                    *a.sh.selection.borrow_mut() = Some(s);
                    // Giữ nguyên dòng đang chọn: người dùng có thể sắp nhấn Enter
                    // và đặt lại thanh chọn, vì dòng đó vừa bị đẩy xuống.
                    if a.tab == Tab::All { a.refresh(true); a.bar = None; }
                }
            }
            Msg::Image { png, w, h, hash, source } => {
                a.sh.store.borrow_mut().add(New { kind: Kind::Image { w, h }, text: "", source: &source, blob: Some(&png), hash, size: png.len() as u64 }, win::now());
                if a.visible && a.tab == Tab::Clip { a.refresh(true); }
            }
        });
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            with(|a| {
                a.draw();
                if let Some(p) = &a.painter { p.blit(dc); }
            });
            let _ = EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == 0xF100 /* SC_KEYMENU */ => {}
        WM_CTLCOLOREDIT => {
            if let Some((c, bg, b)) = with(|a| (a.theme().text, a.theme().bg_top, a.edit_bg)) {
                let dc = HDC(wp.0 as _);
                SetTextColor(dc, gdi(c));
                SetBkColor(dc, gdi(bg));
                return LRESULT(b.0 as isize);
            }
        }
        WM_COMMAND if (wp.0 >> 16) as u32 == 0x0300 /* EN_CHANGE */ => {
            with(|a| if a.visible { a.panel = None; a.refresh(false); });
        }
        WM_ACTIVATE if wp.0 & 0xFFFF == 0 => hide(),
        WM_SETFOCUS => {
            if let Some(e) = with(|a| a.edit) { let _ = SetFocus(Some(e)); }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            // Bấm nhanh nút ‹ › trên lịch: lần bấm thứ hai Windows báo là bấm đúp
            if m == WM_LBUTTONDOWN || matches!(hit(l), Some(Hit::Go(_))) { click(l) } else if matches!(hit(l), Some(Hit::Row(_))) { run_nth(0) }
        }
        WM_MOUSEMOVE => {
            let n = hit(l);
            with(|a| if a.hover != n {
                a.hover = n;
                if let (Some(Hit::Panel(i)), Some(p)) = (n, &mut a.panel) { p.sel = i; }
                a.redraw();
            });
        }
        WM_MOUSEWHEEL => {
            let d = (wp.0 >> 16) as i16 as f32 / 120.0;
            if with(|a| a.panel.is_none() && a.active().is_some_and(|e| e.month().is_some())) == Some(true) {
                // Touchpad gửi nhiều nấc nhỏ: gom đủ một nấc chuột mới đổi tháng
                thread_local!(static ACC: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) });
                let sum = if ACC.get() * d < 0.0 { d } else { ACC.get() + d };
                ACC.set(sum.fract());
                if sum.abs() >= 1.0 {
                    go(Go::Months(-sum.trunc() as i64));
                }
                return LRESULT(0);
            }
            with(|a| {
                let total = a.layout().1;
                a.scroll = (a.scroll - d * ROW * 2.0).clamp(0.0, (total - a.view_h()).max(0.0));
                a.redraw();
            });
        }
        WM_TIMER => match wp.0 {
            T_TRIM => {
                let _ = KillTimer(Some(h), T_TRIM);
                if with(|a| a.visible) == Some(false) && !super::setwin::is_open() {
                    sys::trim_memory();
                }
            }
            T_PASTE => {
                let _ = KillTimer(Some(h), T_PASTE);
                sys::send_paste();
            }
            T_KEYS => {
                let _ = KillTimer(Some(h), T_KEYS);
                if let Some(c) = with(|a| a.pending.take()).flatten() { winman::press(c); }
            }
            T_CLIP => {
                let _ = KillTimer(Some(h), T_CLIP);
                on_clipboard();
            }
            T_CARET => {
                with(|a| { a.caret_on = !a.caret_on; a.redraw(); });
            }
            T_TOAST => {
                let _ = KillTimer(Some(h), T_TOAST);
                with(|a| { a.toast = None; a.redraw(); });
            }
            _ => {}
        },
        WM_HOTKEY => {
            let (vis, tab, sh) = with(|a| (a.visible, a.tab, a.sh.clone())).unwrap();
            match wp.0 {
                1 if vis => hide(),
                1 => show(Tab::All),
                2 if vis && tab == Tab::Clip => hide(),
                2 => show(Tab::Clip),
                3 => { hide(); notewin::toggle(&sh); }
                n => {
                    let id = with(|a| a.win_keys.iter().find(|k| k.0 as usize == n).map(|k| k.1.clone())).flatten();
                    if let Some(id) = id { window(&id); }
                }
            }
        }
        WM_CLIPBOARDUPDATE => { with(|a| a.clip_try = 0); on_clipboard(); }
        win::WM_WAKE => wake(),
        WM_SHOW => show([Tab::All, Tab::Clip, Tab::Calc, Tab::Notes, Tab::Settings, Tab::Files][wp.0.min(5)]),
        WM_TRAY => match l.0 as u32 {
            WM_LBUTTONUP => show(Tab::All),
            WM_RBUTTONUP => tray_menu(h),
            _ => {}
        },
        WM_ENDSESSION if wp.0 != 0 => notewin::close(),
        WM_DESTROY => PostQuitMessage(0),
        _ => {
            thread_local!(static TB: u32 = unsafe { RegisterWindowMessageW(PCWSTR(w("TaskbarCreated").as_ptr())) });
            if m != 0 && TB.with(|t| *t == m) {
                tray(true); // Explorer khởi động lại
            }
            return DefWindowProcW(h, m, wp, l);
        }
    }
    LRESULT(0)
}


/// Hẹn dọn bộ nhớ (ví dụ sau khi đóng cửa sổ Cài đặt).
pub fn trim_later() {
    if let Some(h) = with(|a| a.hwnd) {
        unsafe { SetTimer(Some(h), T_TRIM, 5000, None); }
    }
}
