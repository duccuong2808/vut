//! Quản lý cửa sổ: tính vị trí mới cho từng lệnh. Chỉ là số học, việc dời cửa sổ thật nằm ở `win/winman.rs`.
//! Toạ độ là pixel thật của phần nhìn thấy được (không tính viền trong suốt của Windows).
use crate::i18n::mark;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
impl Rect {
    pub const fn new(l: i32, t: i32, r: i32, b: i32) -> Rect { Rect { l, t, r, b } }
    pub fn w(&self) -> i32 { self.r - self.l }
    pub fn h(&self) -> i32 { self.b - self.t }
    fn sized(l: i32, t: i32, w: i32, h: i32) -> Rect { Rect { l, t, r: l + w, b: t + h } }
    fn inset(&self, d: i32) -> Rect {
        let (x, y) = (d.min((self.w() - 1) / 2), d.min((self.h() - 1) / 2));
        Rect { l: self.l + x, t: self.t + y, r: self.r - x, b: self.b - y }
    }
    pub fn near(&self, o: &Rect, tol: i32) -> bool {
        [(self.l, o.l), (self.t, o.t), (self.r, o.r), (self.b, o.b)].iter().all(|(a, b)| (a - b).abs() <= tol)
    }
    /// Kéo vào trong `a`; to hơn thì thu lại cho vừa.
    fn within(&self, a: &Rect) -> Rect {
        let (w, h) = (self.w().min(a.w()), self.h().min(a.h()));
        Rect::sized(self.l.clamp(a.l, a.r - w), self.t.clamp(a.t, a.b - h), w, h)
    }
    fn centered(a: &Rect, w: i32, h: i32) -> Rect {
        let (w, h) = (w.min(a.w()), h.min(a.h()));
        Rect::sized(a.l + (a.w() - w) / 2, a.t + (a.h() - h) / 2, w, h)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    LeftHalf, RightHalf, TopHalf, BottomHalf,
    TopLeft, TopRight, BottomLeft, BottomRight,
    FirstThird, CenterThird, LastThird, FirstTwoThirds, LastTwoThirds, FirstThreeFourths, LastThreeFourths,
    Maximize, AlmostMaximize, Reasonable, MaxHeight, MaxWidth, Center, CenterHalf, CenterTwoThirds, Larger, Smaller, Restore,
    MoveLeft, MoveRight, MoveUp, MoveDown, EdgeLeft, EdgeRight, EdgeTop, EdgeBottom, NextDisplay, PrevDisplay,
    Fullscreen, PrevDesktop, NextDesktop,
}
use Cmd::*;

pub struct Def {
    pub cmd: Cmd,
    /// Dùng trong khoá kết quả (`cmd:win-…`) và khoá phím tắt (`hotkey_win_…`): không đổi.
    pub id: &'static str,
    pub name: &'static str,
    /// Từ khác cũng tìm ra lệnh này.
    pub words: &'static str,
    /// Phím trong bộ phím kiểu Rectangle, trống = không có.
    pub key: &'static str,
}
const fn d(cmd: Cmd, id: &'static str, name: &'static str, words: &'static str, key: &'static str) -> Def {
    Def { cmd, id, name, words, key }
}

/// Mọi lệnh, theo nhóm như hiện trong Cài đặt.
pub const GROUPS: [(&str, &[Def]); 6] = [
    (mark("Halves"), &[
        d(LeftHalf, "left-half", mark("Left Half"), "window snap left", "Ctrl+Alt+Left"),
        d(RightHalf, "right-half", mark("Right Half"), "window snap right", "Ctrl+Alt+Right"),
        d(TopHalf, "top-half", mark("Top Half"), "window snap upper", "Ctrl+Alt+Up"),
        d(BottomHalf, "bottom-half", mark("Bottom Half"), "window snap lower", "Ctrl+Alt+Down"),
    ]),
    (mark("Quarters"), &[
        d(TopLeft, "top-left", mark("Top Left Quarter"), "window corner", "Ctrl+Alt+U"),
        d(TopRight, "top-right", mark("Top Right Quarter"), "window corner", "Ctrl+Alt+I"),
        d(BottomLeft, "bottom-left", mark("Bottom Left Quarter"), "window corner", "Ctrl+Alt+J"),
        d(BottomRight, "bottom-right", mark("Bottom Right Quarter"), "window corner", "Ctrl+Alt+K"),
    ]),
    (mark("Thirds and fourths"), &[
        d(FirstThird, "first-third", mark("First Third"), "window 1/3", "Ctrl+Alt+D"),
        d(CenterThird, "center-third", mark("Center Third"), "window 1/3", "Ctrl+Alt+F"),
        d(LastThird, "last-third", mark("Last Third"), "window 1/3", "Ctrl+Alt+G"),
        d(FirstTwoThirds, "first-two-thirds", mark("First Two Thirds"), "window 2/3", "Ctrl+Alt+E"),
        d(LastTwoThirds, "last-two-thirds", mark("Last Two Thirds"), "window 2/3", "Ctrl+Alt+T"),
        d(FirstThreeFourths, "first-three-fourths", mark("First Three Fourths"), "window 3/4", ""),
        d(LastThreeFourths, "last-three-fourths", mark("Last Three Fourths"), "window 3/4", ""),
    ]),
    (mark("Size"), &[
        d(Maximize, "maximize", mark("Maximize"), "window full", "Ctrl+Alt+Enter"),
        d(AlmostMaximize, "almost-maximize", mark("Almost Maximize"), "window 90%", ""),
        d(Reasonable, "reasonable-size", mark("Reasonable Size"), "window 60%", ""),
        d(MaxHeight, "maximize-height", mark("Maximize Height"), "window tall", "Ctrl+Alt+Shift+Up"),
        d(MaxWidth, "maximize-width", mark("Maximize Width"), "window wide", ""),
        d(Center, "center", mark("Center"), "window middle", "Ctrl+Alt+C"),
        d(CenterHalf, "center-half", mark("Center Half"), "window middle", ""),
        d(CenterTwoThirds, "center-two-thirds", mark("Center Two Thirds"), "window middle 2/3", ""),
        d(Larger, "larger", mark("Make Larger"), "window grow bigger", "Ctrl+Alt+="),
        d(Smaller, "smaller", mark("Make Smaller"), "window shrink", "Ctrl+Alt+-"),
        d(Restore, "restore", mark("Restore Window"), "window undo", "Ctrl+Alt+Backspace"),
    ]),
    (mark("Move"), &[
        d(MoveLeft, "move-left", mark("Move Left"), "window", ""),
        d(MoveRight, "move-right", mark("Move Right"), "window", ""),
        d(MoveUp, "move-up", mark("Move Up"), "window", ""),
        d(MoveDown, "move-down", mark("Move Down"), "window", ""),
        d(EdgeLeft, "edge-left", mark("Move to Left Edge"), "window", ""),
        d(EdgeRight, "edge-right", mark("Move to Right Edge"), "window", ""),
        d(EdgeTop, "edge-top", mark("Move to Top Edge"), "window", ""),
        d(EdgeBottom, "edge-bottom", mark("Move to Bottom Edge"), "window", ""),
        d(NextDisplay, "next-display", mark("Move to Next Display"), "window monitor screen", "Ctrl+Alt+Win+Right"),
        d(PrevDisplay, "previous-display", mark("Move to Previous Display"), "window monitor screen", "Ctrl+Alt+Win+Left"),
    ]),
    (mark("Full screen and desktops"), &[
        d(Fullscreen, "fullscreen", mark("Toggle Full Screen"), "window f11", ""),
        d(PrevDesktop, "previous-desktop", mark("Switch to Previous Desktop"), "virtual space", ""),
        d(NextDesktop, "next-desktop", mark("Switch to Next Desktop"), "virtual space", ""),
    ]),
];
pub fn defs() -> impl Iterator<Item = &'static Def> {
    GROUPS.iter().flat_map(|g| g.1)
}

impl Cmd {
    /// Lệnh gửi phím cho Windows hoặc ứng dụng, không tự tính vị trí.
    pub fn sends_keys(self) -> bool {
        matches!(self, Fullscreen | PrevDesktop | NextDesktop)
    }
    /// Phần màn hình lệnh này chiếm: x0, y0, x1, y1 từ 0 tới 1.
    pub fn cells(self) -> Option<[f64; 4]> {
        let (h, t) = (0.5, 1.0 / 3.0);
        Some(match self {
            LeftHalf => [0.0, 0.0, h, 1.0],
            RightHalf => [h, 0.0, 1.0, 1.0],
            TopHalf => [0.0, 0.0, 1.0, h],
            BottomHalf => [0.0, h, 1.0, 1.0],
            TopLeft => [0.0, 0.0, h, h],
            TopRight => [h, 0.0, 1.0, h],
            BottomLeft => [0.0, h, h, 1.0],
            BottomRight => [h, h, 1.0, 1.0],
            FirstThird => [0.0, 0.0, t, 1.0],
            CenterThird => [t, 0.0, 1.0 - t, 1.0],
            LastThird => [1.0 - t, 0.0, 1.0, 1.0],
            FirstTwoThirds => [0.0, 0.0, 1.0 - t, 1.0],
            LastTwoThirds => [t, 0.0, 1.0, 1.0],
            FirstThreeFourths => [0.0, 0.0, 0.75, 1.0],
            LastThreeFourths => [0.25, 0.0, 1.0, 1.0],
            CenterHalf => [0.25, 0.0, 0.75, 1.0],
            CenterTwoThirds => [t / 2.0, 0.0, 1.0 - t / 2.0, 1.0],
            Maximize => [0.0, 0.0, 1.0, 1.0],
            _ => return None,
        })
    }
    /// Màn hình dọc: các lệnh chia cột thành chia hàng. Trái/Phải/Trên/Dưới giữ nguyên phía.
    fn turns(self) -> bool {
        matches!(self, FirstThird | CenterThird | LastThird | FirstTwoThirds | LastTwoThirds | FirstThreeFourths | LastThreeFourths | CenterHalf | CenterTwoThirds)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cycle { #[default] None, Sizes, Displays }
impl Cycle {
    pub fn from_key(s: &str) -> Cycle {
        match s { "sizes" => Cycle::Sizes, "displays" => Cycle::Displays, _ => Cycle::None }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Display {
    /// Vùng làm việc, đã trừ taskbar.
    pub area: Rect,
    /// 1.0 = 96 DPI
    pub scale: f32,
}
impl Display {
    fn px(&self, v: f64) -> i32 { (v * self.scale as f64).round() as i32 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Opts {
    pub cycle: Cycle,
    /// Khoảng hở, đơn vị 1/96 inch.
    pub gap: i32,
}
pub const GAP_MAX: i32 = 64;

/// Nơi cửa sổ sẽ tới.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Target {
    pub display: usize,
    pub rect: Rect,
    /// Phóng to thật của Windows (nút □), `rect` là vùng sẽ chiếm.
    pub max: bool,
}

/// Cạnh sát mép màn hình lùi đủ một khoảng hở, cạnh giáp cửa sổ khác lùi một nửa:
/// hai cửa sổ kề nhau cách đúng một khoảng hở.
fn cell(d: &Display, gap: i32, c: [f64; 4]) -> Rect {
    let g = d.px(gap as f64);
    let axis = |lo: i32, len: i32, a: f64, b: f64| {
        let at = |f: f64| lo + (len as f64 * f).round() as i32;
        let s = at(a) + if a <= 0.0 { g } else { g - g / 2 };
        let e = at(b) - if b >= 1.0 { g } else { g / 2 };
        (s, e.max(s + 1))
    };
    let (l, r) = axis(d.area.l, d.area.w(), c[0], c[2]);
    let (t, b) = axis(d.area.t, d.area.h(), c[1], c[3]);
    Rect { l, t, r, b }
}

/// Bấm lặp ở lệnh Nửa: màn hình và phần màn hình của lần bấm thứ `step` (0 = lần đầu).
fn cycled(cmd: Cmd, step: usize, start: usize, n: usize, mode: Cycle) -> Option<(usize, [f64; 4])> {
    let half = matches!(cmd, LeftHalf | RightHalf | TopHalf | BottomHalf);
    match mode {
        Cycle::Sizes if half || cmd == CenterHalf => {
            let s = [0.5, 1.0 / 3.0, 2.0 / 3.0][step % 3];
            Some((start, match cmd {
                LeftHalf => [0.0, 0.0, s, 1.0],
                RightHalf => [1.0 - s, 0.0, 1.0, 1.0],
                TopHalf => [0.0, 0.0, 1.0, s],
                BottomHalf => [0.0, 1.0 - s, 1.0, 1.0],
                _ => [(1.0 - s) / 2.0, 0.0, (1.0 + s) / 2.0, 1.0],
            }))
        }
        // Đi lần lượt qua mọi nửa của mọi màn hình: Trái/Trên đi lùi, Phải/Dưới đi tới
        Cycle::Displays if half && n > 1 => {
            let (dir, side) = if matches!(cmd, LeftHalf | TopHalf) { (-1, 0) } else { (1, 1) };
            let slot = ((2 * start + side) as isize + dir * (step % (2 * n)) as isize).rem_euclid(2 * n as isize) as usize;
            let c = match (matches!(cmd, LeftHalf | RightHalf), slot % 2) {
                (true, 0) => LeftHalf,
                (true, _) => RightHalf,
                (false, 0) => TopHalf,
                _ => BottomHalf,
            };
            Some((slot / 2, c.cells()?))
        }
        _ => None,
    }
}

/// Đích của lệnh. None = không có gì để làm. `cur`: màn hình đang chứa cửa sổ; `start`: màn hình lúc bắt đầu bấm lặp.
pub fn target(cmd: Cmd, displays: &[Display], cur: usize, win: Rect, maximized: bool, o: Opts, step: usize, start: usize) -> Option<Target> {
    let d = displays.get(cur)?;
    let area = d.area;
    let inner = area.inset(d.px(o.gap as f64));
    let at = |rect| Some(Target { display: cur, rect, max: false });
    if let Some((n, c)) = cycled(cmd, step, start.min(displays.len() - 1), displays.len(), o.cycle) {
        let d = &displays[n];
        let c = if cmd.turns() { upright(d, c) } else { c };
        return Some(Target { display: n, rect: cell(d, o.gap, c), max: false });
    }
    if cmd == Maximize && o.gap == 0 {
        return Some(Target { display: cur, rect: area, max: true });
    }
    if let Some(c) = cmd.cells() {
        return at(cell(d, o.gap, if cmd.turns() { upright(d, c) } else { c }));
    }
    let (sx, sy) = ((area.w() as f64 * 0.05).round() as i32, (area.h() as f64 * 0.05).round() as i32);
    let shift = |x: i32, y: i32| Rect::sized(win.l + x, win.t + y, win.w(), win.h()).within(&inner);
    match cmd {
        AlmostMaximize => at(Rect::centered(&area, area.w() * 9 / 10, area.h() * 9 / 10)),
        Reasonable => at(Rect::centered(&area, (area.w() * 6 / 10).min(d.px(1025.0)), (area.h() * 6 / 10).min(d.px(900.0)))),
        MaxHeight => at(Rect { t: inner.t, b: inner.b, ..win.within(&inner) }),
        MaxWidth => at(Rect { l: inner.l, r: inner.r, ..win.within(&inner) }),
        Center => at(Rect::centered(&inner, win.w(), win.h())),
        Larger | Smaller => {
            let new = |v: i32, step: i32, lo: i32, hi: i32| {
                if cmd == Larger { (v + step).min(hi) } else { (v - step).max(lo.min(v)) }
            };
            let lo = |px: f64, len: i32| d.px(px).max((len as f64 * 0.15).round() as i32);
            let w = new(win.w(), sx, lo(200.0, area.w()), inner.w());
            let h = new(win.h(), sy, lo(150.0, area.h()), inner.h());
            if (w, h) == (win.w(), win.h()) {
                return None;
            }
            // Chia đôi phần chênh làm tròn về 0, nên to rồi nhỏ về đúng chỗ cũ
            at(Rect::sized(win.l - (w - win.w()) / 2, win.t - (h - win.h()) / 2, w, h).within(&inner))
        }
        MoveLeft => at(shift(-sx, 0)),
        MoveRight => at(shift(sx, 0)),
        MoveUp => at(shift(0, -sy)),
        MoveDown => at(shift(0, sy)),
        EdgeLeft => at(shift(inner.l - win.l, 0)),
        EdgeRight => at(shift(inner.r - win.r, 0)),
        EdgeTop => at(shift(0, inner.t - win.t)),
        EdgeBottom => at(shift(0, inner.b - win.b)),
        NextDisplay | PrevDisplay => {
            let n = displays.len();
            if n < 2 {
                return None;
            }
            let to = if cmd == NextDisplay { (cur + 1) % n } else { (cur + n - 1) % n };
            let ti = displays[to].area.inset(displays[to].px(o.gap as f64));
            // Giữ nguyên tỉ lệ so với màn hình: đang nửa trái thì sang bên kia vẫn nửa trái
            let map = |v: i32, a0: i32, al: i32, b0: i32, bl: i32| b0 + ((v - a0) as f64 * bl as f64 / al as f64).round() as i32;
            let x = |v| map(v, inner.l, inner.w(), ti.l, ti.w());
            let y = |v| map(v, inner.t, inner.h(), ti.t, ti.h());
            let rect = Rect { l: x(win.l), t: y(win.t), r: x(win.r), b: y(win.b) }.within(&ti);
            Some(Target { display: to, rect: if maximized { displays[to].area } else { rect }, max: maximized })
        }
        _ => None,
    }
}
fn upright(d: &Display, c: [f64; 4]) -> [f64; 4] {
    if d.area.h() > d.area.w() { [c[1], c[0], c[3], c[2]] } else { c }
}

/// Cửa sổ không nhận cỡ `want` mà giữ cỡ w×h: canh theo phía mà lệnh nhắm tới.
pub fn align(want: Rect, w: i32, h: i32, area: Rect) -> Rect {
    let axis = |lo: i32, hi: i32, a0: i32, a1: i32, len: i32| {
        let (before, after) = (lo - a0, a1 - hi);
        // Hai bên gần bằng nhau: canh giữa
        let p = if (before - after).abs() <= 2 { lo + (hi - lo - len) / 2 } else if before < after { lo } else { hi - len };
        p.min(a1 - len).max(a0)
    };
    Rect::sized(axis(want.l, want.r, area.l, area.r, w), axis(want.t, want.b, area.t, area.b, h), w, h)
}

// ───────────────────────── Cỡ tự đặt ─────────────────────────

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dim {
    /// Đơn vị 1/96 inch, như pixel ở mức thu phóng 100%.
    Px(i32),
    Percent(f64),
}
impl Dim {
    /// "800", "800px", "60%", "33,3333 %".
    pub fn parse(s: &str) -> Option<Dim> {
        let s = s.trim().replace(',', ".");
        if let Some(p) = s.strip_suffix('%') {
            let v: f64 = p.trim().parse().ok()?;
            return (v > 0.0 && v <= 100.0).then_some(Dim::Percent(v));
        }
        let v: i32 = s.strip_suffix("px").unwrap_or(&s).trim().parse().ok()?;
        (1..=20000).contains(&v).then_some(Dim::Px(v))
    }
    fn of(self, len: i32, d: &Display) -> i32 {
        let v = match self { Dim::Px(v) => d.px(v as f64), Dim::Percent(p) => (len as f64 * p / 100.0).round() as i32 };
        v.clamp(1, len)
    }
}
impl std::fmt::Display for Dim {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { Dim::Px(v) => write!(f, "{v}"), Dim::Percent(p) => write!(f, "{p}%") }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Custom {
    pub id: u32,
    pub name: String,
    pub w: Dim,
    pub h: Dim,
    /// Ô trên lưới 3×3, từ trái sang phải, trên xuống dưới.
    pub pos: usize,
    pub dx: i32,
    pub dy: i32,
}
pub const NAME_MAX: usize = 40;
pub const OFFSET_MAX: i32 = 5000;
impl Custom {
    pub fn new(id: u32, name: String) -> Custom {
        Custom { id, name, w: Dim::Percent(60.0), h: Dim::Percent(80.0), pos: 4, dx: 0, dy: 0 }
    }
    /// Giá trị một dòng trong config.ini: `rộng|cao|vị trí|lệch x|lệch y|tên`.
    pub fn parse(id: u32, s: &str) -> Option<Custom> {
        let p: Vec<&str> = s.splitn(6, '|').collect();
        let [w, h, pos, dx, dy, name] = p[..] else { return None };
        let off = |s: &str| s.trim().parse::<i32>().ok().filter(|v| v.abs() <= OFFSET_MAX);
        Some(Custom {
            id, name: name.trim().into(), w: Dim::parse(w)?, h: Dim::parse(h)?,
            pos: pos.trim().parse().ok().filter(|p| *p < 9)?, dx: off(dx)?, dy: off(dy)?,
        })
    }
    pub fn line(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}", self.w, self.h, self.pos, self.dx, self.dy, self.name)
    }
    pub fn rect(&self, d: &Display, gap: i32) -> Rect {
        let a = d.area.inset(d.px(gap as f64));
        let (w, h) = (self.w.of(a.w(), d), self.h.of(a.h(), d));
        let at = |k: usize, lo: i32, free: i32| lo + [0, free / 2, free][k];
        Rect::sized(at(self.pos % 3, a.l, a.w() - w) + d.px(self.dx as f64), at(self.pos / 3, a.t, a.h() - h) + d.px(self.dy as f64), w, h).within(&a)
    }
}

// ───────────────────────── Khôi phục và bấm lặp ─────────────────────────

/// Vị trí một cửa sổ: khung, và có đang phóng to không.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Frame { pub rect: Rect, pub max: bool }
impl Frame {
    fn near(&self, o: &Frame, tol: i32) -> bool {
        self.max == o.max && (self.max || self.rect.near(&o.rect, tol))
    }
}
struct Entry {
    id: (isize, u32),
    /// Chỗ ban đầu, trước lần đầu Vụt đụng vào.
    base: Frame,
    /// Chỗ Vụt muốn đặt và chỗ cửa sổ thực sự tới. Khác cả hai = người dùng đã tự dời.
    last: [Frame; 2],
    cmd: Option<Cmd>,
    step: usize,
    start: usize,
}
const REMEMBER: usize = 64;

/// Nhớ trong RAM, không ghi ra đĩa. `id`: (cửa sổ, tiến trình).
#[derive(Default)]
pub struct Memory { list: Vec<Entry> }
impl Memory {
    /// Bỏ các cửa sổ đã đóng.
    pub fn retain(&mut self, alive: impl Fn((isize, u32)) -> bool) {
        self.list.retain(|e| alive(e.id));
    }
    /// Gọi trước khi dời. `now`: chỗ hiện tại; `base`: chỗ để quay về nếu đây là lần đầu; `cur`: màn hình hiện tại.
    /// Trả về (lần bấm thứ mấy, màn hình lúc bắt đầu).
    pub fn begin(&mut self, id: (isize, u32), now: Frame, base: Frame, tol: i32, cmd: Option<Cmd>, cur: usize) -> (usize, usize) {
        let mut e = match self.list.iter().position(|e| e.id == id) {
            Some(i) => self.list.remove(i),
            None => Entry { id, base, last: [now; 2], cmd: None, step: 0, start: cur },
        };
        let same = e.last.iter().any(|l| l.near(&now, tol));
        if !same {
            e.base = base;
        }
        if same && cmd.is_some() && e.cmd == cmd {
            e.step += 1;
        } else {
            (e.step, e.start) = (0, cur);
        }
        e.cmd = cmd;
        let r = (e.step, e.start);
        // Mới dùng nằm cuối; đầy thì quên cái lâu không đụng tới
        self.list.push(e);
        if self.list.len() > REMEMBER {
            self.list.remove(0);
        }
        r
    }
    /// Gọi sau khi dời: chỗ muốn tới, chỗ thực tế.
    pub fn done(&mut self, id: (isize, u32), want: Frame, got: Frame) {
        if let Some(e) = self.list.iter_mut().find(|e| e.id == id) {
            e.last = [want, got];
        }
    }
    pub fn base(&self, id: (isize, u32)) -> Option<Frame> {
        self.list.iter().find(|e| e.id == id).map(|e| e.base)
    }
    /// Lần bấm sau tính lại từ đầu, chỗ khôi phục vẫn giữ.
    pub fn reset_cycle(&mut self, id: (isize, u32)) {
        if let Some(e) = self.list.iter_mut().find(|e| e.id == id) {
            e.cmd = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: Display = Display { area: Rect::new(0, 0, 1920, 1040), scale: 1.0 };
    const TALL: Display = Display { area: Rect::new(1920, 0, 3000, 1880), scale: 1.0 };
    const WIN: Rect = Rect::new(100, 100, 900, 700);
    fn go(cmd: Cmd, gap: i32) -> Rect {
        target(cmd, &[FHD], 0, WIN, false, Opts { gap, ..Default::default() }, 0, 0).unwrap().rect
    }

    #[test]
    fn table_is_complete_and_unique() {
        let v: Vec<_> = defs().collect();
        assert_eq!(v.len(), 39);
        for (i, a) in v.iter().enumerate() {
            for b in &v[i + 1..] {
                assert!(a.id != b.id && a.cmd != b.cmd && a.name != b.name, "{}", a.id);
                assert!(a.key.is_empty() || a.key != b.key, "{} {}", a.id, b.id);
            }
        }
    }
    #[test]
    fn halves_quarters_and_fourths() {
        assert_eq!(go(LeftHalf, 0), Rect::new(0, 0, 960, 1040));
        assert_eq!(go(BottomHalf, 0), Rect::new(0, 520, 1920, 1040));
        assert_eq!(go(TopRight, 0), Rect::new(960, 0, 1920, 520));
        assert_eq!(go(LastThreeFourths, 0), Rect::new(480, 0, 1920, 1040));
        assert_eq!(go(CenterHalf, 0), Rect::new(480, 0, 1440, 1040));
        assert_eq!(go(CenterTwoThirds, 0), Rect::new(320, 0, 1600, 1040));
    }
    #[test]
    fn neighbours_are_exactly_one_gap_apart() {
        for width in [1919, 1920, 1921, 2560, 3441] {
            for gap in [0, 1, 7, 10, 64] {
                for scale in [1.0, 1.25, 1.5] {
                    let d = [Display { area: Rect::new(-13, 5, width - 13, 1045), scale }];
                    let r = |c| target(c, &d, 0, WIN, false, Opts { gap, ..Default::default() }, 0, 0).unwrap().rect;
                    let g = d[0].px(gap as f64);
                    for row in [&[LeftHalf, RightHalf][..], &[FirstThird, CenterThird, LastThird], &[FirstTwoThirds, LastThird], &[FirstThird, LastTwoThirds]] {
                        assert_eq!(r(row[0]).l, -13 + g);
                        assert_eq!(r(row[row.len() - 1]).r, width - 13 - g);
                        for p in row.windows(2) {
                            assert_eq!(r(p[1]).l - r(p[0]).r, g, "{p:?} {width} {gap} {scale}");
                        }
                    }
                    assert_eq!((r(TopHalf).t, r(BottomHalf).b), (5 + g, 1045 - g));
                    assert_eq!(r(BottomHalf).t - r(TopHalf).b, g);
                }
            }
        }
    }
    #[test]
    fn portrait_stacks_columns_but_keeps_sides() {
        let r = |c| target(c, &[TALL], 0, WIN, false, Opts::default(), 0, 0).unwrap().rect;
        assert_eq!(r(FirstThird), Rect::new(1920, 0, 3000, 627));
        assert_eq!(r(LastThreeFourths), Rect::new(1920, 470, 3000, 1880));
        assert_eq!(r(CenterHalf), Rect::new(1920, 470, 3000, 1410));
        assert_eq!(r(LeftHalf), Rect::new(1920, 0, 2460, 1880));
    }
    #[test]
    fn maximize_is_native_only_without_a_gap() {
        let t = |gap| target(Maximize, &[FHD], 0, WIN, false, Opts { gap, ..Default::default() }, 0, 0).unwrap();
        assert_eq!((t(0).max, t(0).rect), (true, FHD.area));
        assert_eq!((t(10).max, t(10).rect), (false, Rect::new(10, 10, 1910, 1030)));
    }
    #[test]
    fn sizes() {
        assert_eq!(go(AlmostMaximize, 0), Rect::new(96, 52, 1824, 988));
        // 60% của 1920 là 1152, chạm trần 1025
        assert_eq!(go(Reasonable, 0), Rect::new(447, 208, 1472, 832));
        assert_eq!(go(Center, 0), Rect::new(560, 220, 1360, 820));
        assert_eq!(go(MaxHeight, 8), Rect::new(100, 8, 900, 1032));
        assert_eq!(go(MaxWidth, 0), Rect::new(0, 100, 1920, 700));
    }
    #[test]
    fn larger_and_smaller_undo_each_other_and_stop_at_limits() {
        let step = |c, w| target(c, &[FHD], 0, w, false, Opts::default(), 0, 0).map(|t| t.rect);
        let odd = Rect::new(301, 211, 1002, 712);
        let up = step(Larger, odd).unwrap();
        assert_eq!((up.w() - odd.w(), up.h() - odd.h()), (96, 52));
        assert_eq!(step(Smaller, up), Some(odd));
        assert_eq!(step(Larger, FHD.area), None);
        // Sàn: 15% của 1920 = 288, 15% của 1040 = 156
        let mut w = odd;
        while let Some(n) = step(Smaller, w) { w = n; }
        assert_eq!((w.w(), w.h()), (288, 156));
        // Cửa sổ vốn nhỏ hơn sàn: không bị phình ra
        assert_eq!(step(Smaller, Rect::new(0, 0, 100, 100)), None);
    }
    #[test]
    fn moving_stays_on_screen() {
        assert_eq!(go(MoveRight, 0), Rect::new(196, 100, 996, 700));
        assert_eq!(go(MoveUp, 0), Rect::new(100, 48, 900, 648));
        assert_eq!(go(EdgeRight, 10), Rect::new(1110, 100, 1910, 700));
        assert_eq!(go(EdgeBottom, 0), Rect::new(100, 440, 900, 1040));
        let off = target(MoveLeft, &[FHD], 0, Rect::new(-500, 900, 300, 1500), false, Opts::default(), 0, 0).unwrap().rect;
        assert_eq!(off, Rect::new(0, 440, 800, 1040));
        let huge = target(EdgeLeft, &[FHD], 0, Rect::new(-50, -50, 5000, 5000), false, Opts::default(), 0, 0).unwrap().rect;
        assert_eq!(huge, FHD.area);
    }
    #[test]
    fn next_display_keeps_the_proportions() {
        let d = [FHD, TALL];
        let t = |c, cur, w, max| target(c, &d, cur, w, max, Opts::default(), 0, 0);
        let left = Rect::new(0, 0, 960, 1040);
        let there = t(NextDisplay, 0, left, false).unwrap();
        assert_eq!((there.display, there.rect), (1, Rect::new(1920, 0, 2460, 1880)));
        assert_eq!(t(NextDisplay, 1, there.rect, false).unwrap().rect, left);
        assert_eq!(t(PrevDisplay, 0, left, false).unwrap().display, 1);
        let m = t(NextDisplay, 0, FHD.area, true).unwrap();
        assert_eq!((m.max, m.rect), (true, TALL.area));
        assert_eq!(target(NextDisplay, &[FHD], 0, left, false, Opts::default(), 0, 0), None);
    }
    #[test]
    fn cycle_sizes() {
        let o = Opts { cycle: Cycle::Sizes, gap: 0 };
        let r = |c, s| target(c, &[FHD], 0, WIN, false, o, s, 0).unwrap().rect;
        assert_eq!([0, 1, 2, 3].map(|s| r(LeftHalf, s).r), [960, 640, 1280, 960]);
        assert_eq!([0, 1, 2].map(|s| r(RightHalf, s).l), [960, 1280, 640]);
        assert_eq!([0, 1, 2].map(|s| r(BottomHalf, s).h()), [520, 347, 693]);
        assert_eq!([0, 1, 2].map(|s| (r(CenterHalf, s).l, r(CenterHalf, s).r)), [(480, 1440), (640, 1280), (320, 1600)]);
        assert_eq!(r(FirstThird, 1), r(FirstThird, 0));
    }
    #[test]
    fn cycle_displays() {
        let o = Opts { cycle: Cycle::Displays, gap: 0 };
        let b = Display { area: Rect::new(1920, 0, 3840, 1040), scale: 1.0 };
        let l = |c, s, start| { let t = target(c, &[FHD, b], start, WIN, false, o, s, start).unwrap(); (t.display, t.rect.l) };
        // Trái: 1 trái → 2 phải → 2 trái → 1 phải → lặp lại
        assert_eq!([0, 1, 2, 3, 4].map(|s| l(LeftHalf, s, 0)), [(0, 0), (1, 2880), (1, 1920), (0, 960), (0, 0)]);
        assert_eq!([0, 1, 2, 3].map(|s| l(RightHalf, s, 0)), [(0, 960), (1, 1920), (1, 2880), (0, 0)]);
        // Một màn hình: đứng yên
        assert_eq!(target(LeftHalf, &[FHD], 0, WIN, false, o, 3, 0).unwrap().rect, go(LeftHalf, 0));
        assert_eq!(l(CenterHalf, 1, 0), (0, 480));
    }
    #[test]
    fn stubborn_windows_align_to_the_side() {
        let a = FHD.area;
        assert_eq!(align(go(RightHalf, 0), 1200, 1040, a), Rect::new(720, 0, 1920, 1040));
        assert_eq!(align(go(LeftHalf, 0), 1200, 1040, a), Rect::new(0, 0, 1200, 1040));
        assert_eq!(align(go(BottomRight, 0), 400, 300, a), Rect::new(1520, 740, 1920, 1040));
        assert_eq!(align(go(CenterHalf, 0), 400, 300, a), Rect::new(760, 370, 1160, 670));
        assert_eq!(align(go(LeftHalf, 0), 2500, 1200, a), Rect::new(0, 0, 2500, 1200));
    }
    #[test]
    fn custom_sizes() {
        assert_eq!(Dim::parse(" 33,3333 %"), Some(Dim::Percent(33.3333)));
        assert_eq!(Dim::parse("800px"), Some(Dim::Px(800)));
        for bad in ["", "0", "0%", "101%", "-5", "abc", "NaN%", "inf%", "99999"] {
            assert_eq!(Dim::parse(bad), None, "{bad}");
        }
        let mut c = Custom { w: Dim::Percent(33.3333), h: Dim::Percent(100.0), pos: 0, ..Custom::new(3, "Cột | đọc".into()) };
        assert_eq!(Custom::parse(3, &c.line()), Some(c.clone()));
        assert_eq!(c.rect(&FHD, 0), go(FirstThird, 0));
        assert_eq!(c.rect(&FHD, 10).l, 10);
        (c.w, c.h, c.pos, c.dx, c.dy) = (Dim::Px(800), Dim::Px(600), 8, -20, -10);
        assert_eq!(c.rect(&FHD, 0), Rect::new(1100, 430, 1900, 1030));
        assert_eq!(c.rect(&Display { scale: 1.5, ..FHD }, 0), Rect::new(690, 125, 1890, 1025));
        // Lớn hơn màn hình thì lấp đầy; lệch ra ngoài thì kéo vào
        (c.w, c.h, c.dx) = (Dim::Px(9000), Dim::Px(9000), 500);
        assert_eq!(c.rect(&FHD, 0), FHD.area);
        for bad in ["", "50%|50%|9|0|0|x", "50%|50%|4|0|x", "a|50%|4|0|0|x"] {
            assert_eq!(Custom::parse(1, bad), None, "{bad}");
        }
    }

    const ID: (isize, u32) = (1, 1);
    fn f(l: i32) -> Frame { Frame { rect: Rect::new(l, 0, l + 100, 100), max: false } }
    #[test]
    fn restore_returns_to_the_start_until_the_user_moves_it() {
        let mut m = Memory::default();
        assert_eq!(m.base(ID), None);
        m.begin(ID, f(0), f(0), 2, Some(LeftHalf), 0);
        m.done(ID, f(10), f(10));
        m.begin(ID, f(10), f(10), 2, Some(Maximize), 0);
        m.done(ID, f(20), f(24));
        // Ứng dụng tự chỉnh lại sau khi được đặt: khớp chỗ muốn hoặc chỗ thật đều là "chưa bị dời"
        m.begin(ID, f(20), f(20), 2, Some(TopRight), 0);
        m.done(ID, f(30), f(30));
        assert_eq!(m.base(ID), Some(f(0)));
        // Lệch 2 điểm vẫn tính là chưa dời, 3 điểm thì đã dời
        m.begin(ID, f(32), f(32), 2, Some(TopLeft), 0);
        m.done(ID, f(40), f(40));
        assert_eq!(m.base(ID), Some(f(0)));
        m.begin(ID, f(43), f(43), 2, Some(TopLeft), 0);
        assert_eq!(m.base(ID), Some(f(43)));
        m.retain(|_| false);
        assert_eq!(m.base(ID), None);
    }
    #[test]
    fn cycle_advances_and_resets() {
        let mut m = Memory::default();
        let mut press = |now: Frame, c, cur| { let r = m.begin(ID, now, now, 2, Some(c), cur); m.done(ID, f(5), f(5)); r };
        assert_eq!(press(f(0), LeftHalf, 1), (0, 1));
        assert_eq!(press(f(5), LeftHalf, 0), (1, 1));
        assert_eq!(press(f(5), LeftHalf, 0), (2, 1));
        assert_eq!(press(f(5), RightHalf, 0), (0, 0));
        assert_eq!(press(f(5), LeftHalf, 0), (0, 0));
        assert_eq!(press(f(50), LeftHalf, 0), (0, 0)); // tự dời
        assert_eq!(press(Frame { max: true, ..f(5) }, LeftHalf, 0), (0, 0)); // tự phóng to
        m.reset_cycle(ID);
        assert_eq!(m.begin(ID, f(5), f(5), 2, Some(LeftHalf), 0).0, 0);
    }
    #[test]
    fn memory_is_bounded() {
        let mut m = Memory::default();
        for i in 0..70 {
            m.begin((i, 1), f(0), f(0), 2, None, 0);
            m.begin((0, 1), f(0), f(0), 2, None, 0); // vẫn đang dùng thì không bị quên
        }
        assert_eq!(m.list.len(), REMEMBER);
        assert!(m.base((0, 1)).is_some() && m.base((69, 1)).is_some() && m.base((1, 1)).is_none());
    }
}
