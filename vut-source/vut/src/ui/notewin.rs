//! Cửa sổ ghi chú nổi: RichEdit ở chế độ chữ thường, tự lưu. Chỉ tồn tại khi đang mở.
use super::{app::{current, dress, gdi, show}, icons::Glyph, paint::{Al, Font, Painter, R}, theme::*};
use crate::{ext::{tf, tr, Sh, Tab}, win::{sys, w}};
use std::{cell::RefCell, path::{Path, PathBuf}};
use vut_core::notes;
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::{GetModuleHandleW, LoadLibraryW},
        UI::{Controls::RichEdit::*, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const HEAD: f32 = 46.0;
const T_SAVE: usize = 1;

struct Note {
    hwnd: HWND,
    edit: HWND,
    sh: Sh,
    path: Option<PathBuf>,
    mtime: i64,
    dirty: bool,
    top: bool,
    status: String,
    scale: f32,
    width: i32,
    painter: Option<Painter>,
    hits: Vec<(R, Btn)>,
    hover: Option<Btn>,
    bg: HBRUSH,
}
#[derive(Clone, Copy, PartialEq)]
enum Btn { New, List, Top, Close }

thread_local!(static NOTE: RefCell<Option<Note>> = const { RefCell::new(None) });
fn with<T>(f: impl FnOnce(&mut Note) -> T) -> Option<T> {
    NOTE.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}
/// Xem `ui::shutdown`.
pub fn release() {
    drop(NOTE.take());
}

impl Note {
    fn theme(&self) -> &'static Theme { current(&self.sh).solid() }
    /// Dòng ngăn bằng '\r', chỉ số khớp với EM_EXGETSEL.
    fn raw(&self) -> Vec<u16> {
        unsafe {
            let n = GetWindowTextLengthW(self.edit) as usize + 2;
            let mut b = vec![0u16; n];
            let g = GETTEXTEX { cb: (n * 2) as u32, flags: GETTEXTEX_FLAGS(0), codepage: 1200, ..Default::default() };
            let got = SendMessageW(self.edit, EM_GETTEXTEX, Some(WPARAM(&g as *const _ as usize)), Some(LPARAM(b.as_mut_ptr() as isize)));
            b.truncate(got.0 as usize);
            b
        }
    }
    fn text(&self) -> String {
        String::from_utf16_lossy(&self.raw()).replace("\r\n", "\n").replace(['\r', '\u{b}'], "\n")
    }
    fn save(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        unsafe { let _ = KillTimer(Some(self.hwnd), T_SAVE); }
        let body = self.text();
        if self.path.is_none() && body.trim().is_empty() {
            return;
        }
        match notes::save(&self.sh.notes_dir(), self.path.as_deref(), self.mtime, &body) {
            Ok(s) => {
                let (p, t, msg) = match s {
                    notes::Saved::Ok(p, t) => (p, t, tr("Saved")),
                    notes::Saved::Conflict(p, t) => (p, t, tr("File changed elsewhere, saved as a separate copy")),
                };
                self.sh.config.borrow_mut().set("last_note", &p.to_string_lossy());
                self.path = Some(p);
                self.mtime = t;
                self.status = msg.into();
            }
            Err(e) => {
                self.dirty = true;
                self.status = tf("Couldn't save: {}", &[&e]);
            }
        }
        self.redraw();
    }
    fn redraw(&self) {
        let r = RECT { left: 0, top: 0, right: 100000, bottom: (HEAD * self.scale) as i32 };
        unsafe { let _ = InvalidateRect(Some(self.hwnd), Some(&r), false); }
    }
    fn draw(&mut self) {
        let (pw, ph) = (self.width.max(1), (HEAD * self.scale).round() as i32);
        if self.painter.as_ref().is_none_or(|p| p.pw != pw || p.ph != ph) {
            self.painter = Painter::new(pw, ph, self.scale, false).ok();
        }
        let Some(p) = &self.painter else { return };
        let t = self.theme();
        let width = pw as f32 / self.scale;
        p.begin();
        p.fill(R::new(0.0, 0.0, width, HEAD), 0.0, t.bg_top, 1.0);
        p.mark(18.0, 15.0, 16.0, t.hue(Hue::Tim));
        let mut x = width - 10.0;
        self.hits.clear();
        for (b, g) in [(Btn::Close, Glyph::Close), (Btn::Top, Glyph::Pin), (Btn::New, Glyph::Plus), (Btn::List, Glyph::Text)] {
            // Nút danh sách có chữ, trừ khi cửa sổ quá hẹp
            let label = if b == Btn::List && width >= 360.0 { tr("All notes") } else { "" };
            let lw = if label.is_empty() { 0.0 } else { p.measure(label, Font::Small) + 10.0 };
            x -= 32.0 + lw;
            let r = R::new(x, 8.0, 30.0 + lw, 30.0);
            if self.hover == Some(b) {
                p.fill(r, 9.0, if b == Btn::Close { t.danger } else { t.text }, 0.13);
            }
            let c = if b == Btn::Top && self.top { if t.light { t.hue(Hue::Nghe) } else { t.accent } } else { t.dim };
            p.glyph(g, r.x + 7.0, r.y + 7.0, 16.0, c);
            if lw > 0.0 {
                p.text(label, R::new(r.x + 29.0, r.y, lw, r.h), Font::Small, c, Al::L);
            }
            self.hits.push((r, b));
        }
        p.text(&self.status, R::new(44.0, 0.0, x - 52.0, HEAD), Font::Small, t.dim, Al::L);
        p.end();
    }
    fn line_at_caret(&self) -> (CHARRANGE, usize, usize, String) {
        let mut c = CHARRANGE::default();
        unsafe { SendMessageW(self.edit, EM_EXGETSEL, None, Some(LPARAM(&mut c as *mut _ as isize))); }
        let t = self.raw();
        let at = (c.cpMin as usize).min(t.len());
        let a = t[..at].iter().rposition(|x| *x == 13 || *x == 11).map_or(0, |i| i + 1);
        let b = t[at..].iter().position(|x| *x == 13 || *x == 11).map_or(t.len(), |i| at + i);
        (c, a, b, String::from_utf16_lossy(&t[a..b]))
    }
}

fn replace(edit: HWND, a: usize, b: usize, s: &str) {
    let r = CHARRANGE { cpMin: a as i32, cpMax: b as i32 };
    unsafe {
        SendMessageW(edit, EM_EXSETSEL, None, Some(LPARAM(&r as *const _ as isize)));
        SendMessageW(edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(w(s).as_ptr() as isize)));
    }
}

/// Phím tắt ghi chú: đang mở thì đóng, chưa mở thì mở ghi chú gần nhất.
pub fn toggle(sh: &Sh) {
    if let Some(h) = with(|n| n.hwnd) {
        unsafe {
            if GetForegroundWindow() == h {
                close();
            } else {
                let _ = SetForegroundWindow(h);
            }
        }
        return;
    }
    let last = PathBuf::from(sh.config.borrow().get("last_note", ""));
    let p = if last.is_file() { Some(last) } else { notes::list(&sh.notes_dir()).into_iter().next().map(|n| n.path) };
    open(sh, p, "");
}

pub fn open(sh: &Sh, path: Option<PathBuf>, body: &str) {
    with(|n| n.save());
    if with(|_| ()).is_none() && create(sh).is_err() {
        return;
    }
    let Some((hwnd, edit)) = with(|n| (n.hwnd, n.edit)) else { return };
    let text = path.as_deref().and_then(notes::read).unwrap_or_else(|| body.to_string());
    let text = text.replace("\r\n", "\n");
    unsafe {
        let _ = SetWindowTextW(edit, PCWSTR(w(&text.replace('\n', "\r\n")).as_ptr()));
        style(sh, edit);
        SendMessageW(edit, EM_EMPTYUNDOBUFFER, None, None);
        let r = CHARRANGE { cpMin: i32::MAX, cpMax: i32::MAX };
        SendMessageW(edit, EM_EXSETSEL, None, Some(LPARAM(&r as *const _ as isize)));
        with(|n| {
            n.mtime = path.as_deref().map_or(0, notes::mtime);
            n.status = path.as_ref().and_then(|p| p.file_stem()).map_or(tr("New note").into(), |s| s.to_string_lossy().into_owned());
            if let Some(p) = &path {
                n.sh.config.borrow_mut().set("last_note", &p.to_string_lossy());
            }
            n.path = path;
            n.dirty = n.path.is_none() && !text.trim().is_empty();
            if n.dirty { n.save(); }
            n.redraw();
        });
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(edit));
    }
}
const EM_EMPTYUNDOBUFFER: u32 = 0x00CD;
const EM_REPLACESEL: u32 = 0x00C2;

/// Tệp sắp bị xoá: bỏ bản đang mở mà không lưu lại.
pub fn forget(p: &Path) {
    if with(|n| { let m = n.path.as_deref() == Some(p); if m { n.dirty = false; } m }) == Some(true) {
        close();
    }
}

pub fn close() {
    let Some(h) = with(|n| {
        n.save();
        let mut r = RECT::default();
        unsafe { let _ = GetWindowRect(n.hwnd, &mut r); }
        n.sh.config.borrow_mut().set("note_rect", &format!("{} {} {} {}", r.left, r.top, r.right, r.bottom));
        n.hwnd
    }) else { return };
    let n = NOTE.with(|a| a.borrow_mut().take());
    unsafe {
        let _ = DestroyWindow(h);
        if let Some(n) = n { let _ = DeleteObject(n.bg.into()); }
    }
}

fn style(sh: &Sh, edit: HWND) {
    let t = current(sh).solid();
    unsafe {
        SendMessageW(edit, EM_SETBKGNDCOLOR, Some(WPARAM(0)), Some(LPARAM(gdi(t.bg).0 as isize)));
        let mut f = CHARFORMAT2W::default();
        f.Base.cbSize = size_of::<CHARFORMAT2W>() as u32;
        f.Base.dwMask = CFM_COLOR | CFM_FACE | CFM_SIZE | CFM_BOLD | CFM_ITALIC | CFM_UNDERLINE;
        f.Base.dwEffects = CFE_EFFECTS(0);
        f.Base.yHeight = 230; // twip: 11.5pt
        f.Base.crTextColor = gdi(t.text);
        "Segoe UI".encode_utf16().zip(f.Base.szFaceName.iter_mut()).for_each(|(c, d)| *d = c);
        SendMessageW(edit, EM_SETCHARFORMAT, Some(WPARAM(SCF_ALL as usize)), Some(LPARAM(&f as *const _ as isize)));
        let mut p = PARAFORMAT2::default();
        p.Base.cbSize = size_of::<PARAFORMAT2>() as u32;
        p.Base.dwMask = PFM_LINESPACING;
        p.dyLineSpacing = 25; // 1.25 dòng
        p.bLineSpacingRule = 5;
        SendMessageW(edit, EM_SETPARAFORMAT, None, Some(LPARAM(&p as *const _ as isize)));
    }
}

fn create(sh: &Sh) -> windows::core::Result<()> {
    unsafe {
        LoadLibraryW(PCWSTR(w("Msftedit.dll").as_ptr()))?;
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let cls = w("VutNote");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        });
        let v: Vec<i32> = sh.config.borrow().get("note_rect", "").split(' ').filter_map(|s| s.parse().ok()).collect();
        let on_screen = v.len() == 4 && !MonitorFromRect(&RECT { left: v[0], top: v[1], right: v[2], bottom: v[3] }, MONITOR_DEFAULTTONULL).is_invalid();
        let top = sh.config.borrow().flag("note_top", true);
        let hwnd = CreateWindowExW(if top { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) }, PCWSTR(cls.as_ptr()), PCWSTR(w(tr("Notes")).as_ptr()), WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN, 0, 0, 100, 100, None, None, Some(inst), None)?;
        let edit = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(w("RICHEDIT50W").as_ptr()), None, WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | ES_NOHIDESEL) as u32), 0, 0, 10, 10, Some(hwnd), None, Some(inst), None)?;
        SendMessageW(edit, EM_SETTEXTMODE, Some(WPARAM(1 | 8) /* TM_PLAINTEXT | TM_MULTILEVELUNDO */), None);
        SendMessageW(edit, EM_EXLIMITTEXT, None, Some(LPARAM(1024 * 1024)));
        SendMessageW(edit, EM_SETEVENTMASK, None, Some(LPARAM(ENM_CHANGE as isize)));
        let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let t = current(sh).solid();
        dress(hwnd, t, Blur::System);
        NOTE.with(|n| *n.borrow_mut() = Some(Note {
            hwnd, edit, sh: sh.clone(), path: None, mtime: 0, dirty: false, top, status: String::new(), scale, width: 1, painter: None,
            hits: vec![], hover: None, bg: CreateSolidBrush(gdi(t.bg)),
        }));
        let (x, y, cx, cy) = if on_screen {
            (v[0], v[1], v[2] - v[0], v[3] - v[1])
        } else {
            let mut wa = RECT::default();
            let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            let (cx, cy) = ((440.0 * scale) as i32, (480.0 * scale) as i32);
            (wa.right - cx - (32.0 * scale) as i32, wa.top + (wa.bottom - wa.top - cy) / 3, cx, cy)
        };
        let _ = SetWindowPos(hwnd, None, x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        Ok(())
    }
}

fn press(b: Btn) {
    let Some((h, sh)) = with(|n| (n.hwnd, n.sh.clone())) else { return };
    match b {
        Btn::Close => close(),
        Btn::New => open(&sh, None, ""),
        Btn::List => { with(|n| n.save()); show(Tab::Notes) }
        Btn::Top => {
            let top = with(|n| { n.top = !n.top; n.redraw(); n.top }).unwrap();
            sh.config.borrow_mut().set("note_top", if top { "1" } else { "0" });
            unsafe { let _ = SetWindowPos(h, Some(if top { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        }
    }
}

unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if m == WM_KEYDOWN {
        let vk = VIRTUAL_KEY(wp.0 as u16);
        SKIP_CR.with(|s| s.set(false));
        if sys::down(VK_CONTROL) && !sys::down(VK_MENU) {
            match vk {
                VK_N => { press(Btn::New); return LRESULT(0); }
                VK_P => { press(Btn::List); return LRESULT(0); }
                VK_T => { press(Btn::Top); return LRESULT(0); }
                VK_W => { press(Btn::Close); return LRESULT(0); }
                VK_S => { with(|n| { n.dirty = true; n.save() }); return LRESULT(0); }
                VK_RETURN => {
                    if let Some((c, a, b, line)) = with(|n| n.line_at_caret()) {
                        let new = notes::toggle_todo(&line);
                        let d = new.encode_utf16().count() as i32 - line.encode_utf16().count() as i32;
                        replace(h, a, b, &new);
                        let at = (c.cpMin + d).max(a as i32);
                        let r = CHARRANGE { cpMin: at, cpMax: at };
                        SendMessageW(h, EM_EXSETSEL, None, Some(LPARAM(&r as *const _ as isize)));
                    }
                    return LRESULT(0);
                }
                // phím định dạng của RichEdit, không có nghĩa với chữ thường
                VK_E | VK_R | VK_L | VK_J | VK_1 | VK_2 | VK_5 => return LRESULT(0),
                _ => {}
            }
        } else if vk == VK_ESCAPE {
            press(Btn::Close);
            return LRESULT(0);
        } else if vk == VK_RETURN && !sys::down(VK_SHIFT) {
            if let Some((c, a, b, line)) = with(|n| n.line_at_caret()) {
                if c.cpMin == c.cpMax && c.cpMin as usize == b {
                    match notes::continue_list(&line) {
                        Some(p) if p.is_empty() => { SKIP_CR.with(|s| s.set(true)); replace(h, a, b, ""); return LRESULT(0); }
                        Some(p) => { SKIP_CR.with(|s| s.set(true)); replace(h, b, b, &format!("\r{p}")); return LRESULT(0); }
                        None => {}
                    }
                }
            }
        }
    }
    if m == WM_CHAR && (wp.0 == 27 || wp.0 == 10 || (wp.0 == 13 && SKIP_CR.with(|s| s.replace(false)))) {
        return LRESULT(0);
    }
    DefSubclassProc(h, m, wp, l)
}
thread_local!(static SKIP_CR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let pt = || ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    match m {
        // Bỏ khung hệ thống nhưng giữ đổ bóng và khả năng kéo giãn
        WM_NCCALCSIZE if wp.0 != 0 => return LRESULT(0),
        WM_NCACTIVATE => return LRESULT(1),
        WM_NCHITTEST => {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let (x, y) = pt();
            let s = with(|n| n.scale).unwrap_or(1.0);
            let e = (7.0 * s) as i32;
            let (lft, rgt, top, bot) = (x < r.left + e, x >= r.right - e, y < r.top + e, y >= r.bottom - e);
            let (lx, ly) = ((x - r.left) as f32 / s, (y - r.top) as f32 / s);
            let btn = with(|n| n.hits.iter().any(|b| b.0.has(lx, ly))) == Some(true);
            let v = match (lft, rgt, top, bot) {
                (true, _, true, _) => HTTOPLEFT, (_, true, true, _) => HTTOPRIGHT, (true, _, _, true) => HTBOTTOMLEFT, (_, true, _, true) => HTBOTTOMRIGHT,
                (true, ..) => HTLEFT, (_, true, ..) => HTRIGHT, (_, _, true, _) => HTTOP, (.., true) => HTBOTTOM,
                _ if btn => HTCLIENT,
                _ if ly < HEAD => HTCAPTION,
                _ => HTCLIENT,
            };
            return LRESULT(v as isize);
        }
        WM_GETMINMAXINFO => {
            let i = &mut *(l.0 as *mut MINMAXINFO);
            let s = with(|n| n.scale).unwrap_or(1.0);
            i.ptMinTrackSize = POINT { x: (280.0 * s) as i32, y: (180.0 * s) as i32 };
        }
        WM_SIZE => {
            let (cx, cy) = pt();
            if let Some((e, s)) = with(|n| { n.width = cx; (n.edit, n.scale) }) {
                let k = |v: f32| (v * s) as i32;
                let _ = SetWindowPos(e, None, k(20.0), k(HEAD + 6.0), cx - k(26.0), cy - k(HEAD + 18.0), SWP_NOZORDER | SWP_NOACTIVATE);
                let _ = InvalidateRect(Some(h), None, false);
            }
        }
        WM_DPICHANGED => {
            with(|n| n.scale = (wp.0 & 0xFFFF) as f32 / 96.0);
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            with(|n| {
                n.draw();
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                r.top = (HEAD * n.scale).round() as i32;
                FillRect(dc, &r, n.bg);
                if let Some(p) = &n.painter { p.blit(dc); }
            });
            let _ = EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_COMMAND if (wp.0 >> 16) as u32 == 0x0300 => {
            with(|n| {
                n.dirty = true;
                SetTimer(Some(n.hwnd), T_SAVE, 700, None);
            });
        }
        WM_TIMER if wp.0 == T_SAVE => {
            let _ = KillTimer(Some(h), T_SAVE);
            with(|n| n.save());
        }
        WM_LBUTTONUP | WM_MOUSEMOVE => {
            let (x, y) = pt();
            let b = with(|n| n.hits.iter().find(|b| b.0.has(x as f32 / n.scale, y as f32 / n.scale)).map(|b| b.1)).flatten();
            if m == WM_LBUTTONUP {
                if let Some(b) = b { press(b); }
            } else {
                with(|n| if n.hover != b { n.hover = b; n.redraw(); });
            }
        }
        WM_NCMOUSEMOVE => { with(|n| if n.hover.take().is_some() { n.redraw(); }); }
        WM_SETFOCUS => { if let Some(e) = with(|n| n.edit) { let _ = SetFocus(Some(e)); } }
        WM_ACTIVATE if wp.0 & 0xFFFF == 0 => { with(|n| n.save()); }
        WM_CLOSE => close(),
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}
