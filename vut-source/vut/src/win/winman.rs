//! Dời và đổi cỡ cửa sổ của ứng dụng khác. Phần tính vị trí ở `vut_core::layout`.
use super::{main_hwnd, sys};
use std::cell::RefCell;
use vut_core::layout::*;
use windows::{core::BOOL, Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
}};

/// Lệnh có sẵn, hoặc một cỡ tự đặt.
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Cmd(Cmd), Custom(Custom) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fail {
    /// Không có cửa sổ nào để dời.
    None,
    /// Đang toàn màn hình.
    Fullscreen,
    /// Ứng dụng không trả lời.
    Busy,
    /// Chạy bằng quyền cao hơn Vụt.
    Denied,
}

/// Ứng dụng treo thì bỏ cuộc sau ngần này ms, để Vụt không treo theo.
const PING: u32 = 250;

thread_local!(static MEM: RefCell<Memory> = RefCell::default());

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn style(h: HWND) -> WINDOW_STYLE {
    WINDOW_STYLE(unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32)
}
/// Màn hình nền, taskbar, Start: không phải cửa sổ ứng dụng.
fn shell(h: HWND) -> bool {
    matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland")
}
fn cloaked(h: HWND) -> bool {
    let mut c = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as _, 4).is_ok() && c != 0 }
}
fn usable(h: HWND) -> bool {
    unsafe { !h.is_invalid() && h != main_hwnd() && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !cloaked(h) && !shell(h) }
}

/// Cửa sổ dùng gần nhất: `h` nếu nó dời được, không thì cửa sổ ứng dụng trên cùng.
pub fn pick(h: HWND) -> Option<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        if usable(h) && !ex.contains(WS_EX_TOOLWINDOW) && !ex.contains(WS_EX_NOACTIVATE) && GetWindowTextLengthW(h) > 0 {
            *(l.0 as *mut HWND) = h;
            return FALSE;
        }
        TRUE
    }
    unsafe {
        let root = GetAncestor(h, GA_ROOT);
        if usable(root) {
            return Some(root);
        }
        let mut found = HWND::default();
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
        (!found.is_invalid()).then_some(found)
    }
}

/// Các màn hình từ trái sang phải, kèm tay cầm của chúng.
fn displays() -> Vec<(HMONITOR, Display)> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut x, mut y) = (96, 96);
        if GetMonitorInfoW(m, &mut i).as_bool() {
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            (*(l.0 as *mut Vec<(HMONITOR, Display)>)).push((m, Display { area: rect(i.rcWork), scale: x as f32 / 96.0 }));
        }
        TRUE
    }
    let mut v: Vec<(HMONITOR, Display)> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)); }
    v.sort_by_key(|d| (d.1.area.l, d.1.area.t));
    v
}

fn outer(h: HWND) -> Rect {
    let mut r = RECT::default();
    unsafe { let _ = GetWindowRect(h, &mut r); }
    rect(r)
}
/// Phần nhìn thấy: Windows để viền trong suốt vài pixel quanh cửa sổ để dễ kéo.
fn visible(h: HWND) -> Rect {
    let mut r = RECT::default();
    let ok = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_ok() };
    if ok && r.right > r.left { rect(r) } else { outer(h) }
}
fn frame(h: HWND) -> Frame {
    Frame { rect: visible(h), max: unsafe { IsZoomed(h).as_bool() } }
}
fn fullscreen(h: HWND) -> bool {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let known = unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() };
    known && !style(h).contains(WS_CAPTION) && visible(h) == rect(i.rcMonitor)
}

fn set(h: HWND, r: Rect, size: bool) -> Result<(), Fail> {
    let f = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | if size { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOSIZE };
    unsafe { SetWindowPos(h, None, r.l, r.t, r.w(), r.h(), f) }.map_err(|e| if e.code() == E_ACCESSDENIED { Fail::Denied } else { Fail::None })
}
/// Đặt phần nhìn thấy vào đúng `want`. `area`: vùng làm việc của màn hình đích.
fn place(h: HWND, want: Rect, area: Rect) -> Result<(), Fail> {
    let sizable = style(h).contains(WS_THICKFRAME);
    // Lần hai cho cửa sổ vừa đổi mức thu phóng khi sang màn hình khác; viền cũng đổi theo
    for _ in 0..2 {
        let (o, v) = (outer(h), visible(h));
        let to = if sizable { want } else { align(want, v.w(), v.h(), area) };
        if v == to {
            return Ok(());
        }
        set(h, Rect::new(to.l + o.l - v.l, to.t + o.t - v.t, to.r + o.r - v.r, to.b + o.b - v.b), sizable)?;
    }
    // Ứng dụng có cỡ tối thiểu: canh lại một lần theo phía của lệnh
    let (o, v) = (outer(h), visible(h));
    if (v.w(), v.h()) != (want.w(), want.h()) {
        let to = align(want, v.w(), v.h(), area);
        if v != to {
            set(h, Rect::new(to.l + o.l - v.l, to.t + o.t - v.t, 0, 0), false)?;
        }
    }
    Ok(())
}

fn placement(h: HWND) -> WINDOWPLACEMENT {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { let _ = GetWindowPlacement(h, &mut p); }
    p
}
/// Đổi chỗ lúc không phóng to, và có phóng to hay không, trong một bước (không nháy qua chỗ cũ).
fn set_placement(h: HWND, normal: Rect, show: SHOW_WINDOW_CMD) -> Result<(), Fail> {
    let p = WINDOWPLACEMENT { showCmd: show.0 as u32, flags: Default::default(), rcNormalPosition: RECT { left: normal.l, top: normal.t, right: normal.r, bottom: normal.b }, ..placement(h) };
    unsafe { SetWindowPlacement(h, &p) }.map_err(|e| if e.code() == E_ACCESSDENIED { Fail::Denied } else { Fail::None })
}

fn alive(h: HWND) -> Result<(), Fail> {
    unsafe {
        SetLastError(ERROR_SUCCESS);
        if SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, PING, None).0 != 0 {
            return Ok(());
        }
        Err(if GetLastError() == ERROR_ACCESS_DENIED { Fail::Denied } else { Fail::Busy })
    }
}

/// Dời `h` (lấy từ `pick`). Các lệnh gửi phím thì dùng `press`.
pub fn run(h: HWND, act: &Act, o: Opts) -> Result<(), Fail> {
    if fullscreen(h) {
        return Err(Fail::Fullscreen);
    }
    alive(h)?;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    let id = (h.0 as isize, pid);
    MEM.with_borrow_mut(|m| m.retain(|(h, p)| {
        let mut now = 0;
        unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut now)); }
        now == p
    }));

    let (mons, ds): (Vec<_>, Vec<_>) = displays().into_iter().unzip();
    let on = |h: HWND| unsafe { let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST); mons.iter().position(|x| *x == m).unwrap_or(0) };
    let cur = on(h);
    let Some(d) = ds.get(cur) else { return Err(Fail::None) };
    let now = frame(h);

    if *act == Act::Cmd(Cmd::Restore) {
        let Some(base) = MEM.with_borrow(|m| m.base(id)) else { return Ok(()) };
        if base.max {
            set_placement(h, base.rect, SW_SHOWMAXIMIZED)?;
        } else {
            if now.max {
                set_placement(h, base.rect, SW_SHOWNOACTIVATE)?;
            }
            // Chỗ cũ là do người dùng đặt nên trả về y nguyên, kể cả khi thò ra ngoài màn hình
            place(h, base.rect, base.rect)?;
        }
        MEM.with_borrow_mut(|m| { m.done(id, if base.max { frame(h) } else { base }, frame(h)); m.reset_cycle(id); });
        return Ok(());
    }

    // Đang phóng to thì chỗ để quay về là khung lúc chưa phóng to (toạ độ của WINDOWPLACEMENT)
    let base = if now.max { Frame { rect: rect(placement(h).rcNormalPosition), max: true } } else { now };
    let cmd = match act { Act::Cmd(c) => Some(*c), Act::Custom(_) => None };
    let tol = (2.0 * d.scale).ceil() as i32;
    let (step, start) = MEM.with_borrow_mut(|m| m.begin(id, now, base, tol, cmd, cur));
    let t = match act {
        Act::Cmd(c) => target(*c, &ds, cur, now.rect, now.max, o, step, start),
        Act::Custom(c) => Some(Target { display: cur, rect: c.rect(d, o.gap), max: false }),
    };
    let Some(mut t) = t else { return Ok(()) };
    // Cửa sổ không có nút phóng to (hộp thoại): chỉ canh giữa
    t.max &= style(h).contains(WS_MAXIMIZEBOX);
    let area = ds[t.display].area;
    if now.max && t.display == cur && (t.max || t.rect.near(&area, tol)) {
        return Ok(());
    }
    if now.max {
        set_placement(h, t.rect, SW_SHOWNOACTIVATE)?;
    }
    if !t.max || t.display != cur {
        place(h, t.rect, area)?;
    }
    if t.max {
        unsafe { let _ = ShowWindow(h, SW_SHOWMAXIMIZED); }
    }
    let got = frame(h);
    MEM.with_borrow_mut(|m| m.done(id, if t.max { got } else { Frame { rect: t.rect, max: false } }, got));
    Ok(())
}

/// Toàn màn hình (F11) hoặc đổi desktop ảo: gửi phím tới Windows / cửa sổ đang dùng.
pub fn press(c: Cmd) {
    match c {
        Cmd::Fullscreen => {
            let h = unsafe { GetForegroundWindow() };
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
            MEM.with_borrow_mut(|m| m.reset_cycle((h.0 as isize, pid)));
            sys::send_chord(&[VK_F11], false);
        }
        Cmd::PrevDesktop => sys::send_chord(&[VK_LCONTROL, VK_LWIN, VK_LEFT], true),
        Cmd::NextDesktop => sys::send_chord(&[VK_LCONTROL, VK_LWIN, VK_RIGHT], true),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{core::{w, PCWSTR}, Win32::System::LibraryLoader::GetModuleHandleW};

    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
        // Cửa sổ "bướng": không chịu nhỏ hơn 1000×400
        if m == WM_GETMINMAXINFO && class(h) == "VutTestStubborn" {
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 1000, y: 400 };
            return LRESULT(0);
        }
        DefWindowProcW(h, m, wp, l)
    }
    /// Cửa sổ thật trên màn hình, không chiếm focus.
    fn window(cls: PCWSTR, st: WINDOW_STYLE) -> HWND {
        unsafe {
            let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let inst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: cls, ..Default::default() });
            let h = CreateWindowExW(WS_EX_NOACTIVATE, cls, w!("Vut test"), st, 100, 100, 640, 480, None, None, Some(inst), None).unwrap();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            h
        }
    }
    fn go(h: HWND, c: Cmd, o: Opts) -> Frame {
        run(h, &Act::Cmd(c), o).unwrap();
        frame(h)
    }
    fn area(h: HWND) -> Rect {
        let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
        displays().into_iter().find(|d| d.0 == m).unwrap().1.area
    }

    // Cần màn hình thật: cargo test -- --ignored
    #[test]
    #[ignore]
    fn real_windows_land_exactly_and_restore() {
        let h = window(w!("VutTestPlain"), WS_OVERLAPPEDWINDOW);
        let (a, o) = (area(h), Opts::default());
        let first = frame(h);
        assert_eq!(go(h, Cmd::Restore, o), first, "chưa dời thì khôi phục không làm gì");
        let l = go(h, Cmd::LeftHalf, o).rect;
        assert_eq!((l.l, l.t, l.b), (a.l, a.t, a.b));
        let r = go(h, Cmd::RightHalf, o).rect;
        assert_eq!((r.l, r.r), (l.r, a.r), "hai nửa khít nhau");
        let m = go(h, Cmd::Maximize, o);
        assert!(m.max);
        let q = go(h, Cmd::TopRight, o);
        assert!(!q.max && q.rect.t == a.t && q.rect.r == a.r, "{q:?} {a:?}");
        assert_eq!(go(h, Cmd::Restore, o), first);

        let g = Opts { gap: 10, ..o };
        assert!(!go(h, Cmd::Maximize, g).max);
        assert_eq!(go(h, Cmd::Restore, g), first);

        // Bấm lặp
        let s = Opts { cycle: Cycle::Sizes, ..o };
        let ws = [0; 4].map(|_| go(h, Cmd::LeftHalf, s).rect.w());
        assert!(ws[1] < ws[0] && ws[0] < ws[2] && ws[3] == ws[0], "{ws:?}");
        assert_eq!(go(h, Cmd::Restore, s), first);
        let big = go(h, Cmd::Larger, o);
        assert!(big.rect.w() > first.rect.w());
        assert_eq!(go(h, Cmd::Smaller, o), first);

        // Người dùng tự phóng to: chỗ khôi phục mới là trạng thái phóng to
        unsafe { let _ = ShowWindow(h, SW_SHOWMAXIMIZED); }
        assert!(!go(h, Cmd::LeftHalf, o).max);
        assert!(go(h, Cmd::Restore, o).max);
        unsafe { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        assert_eq!(frame(h), first, "khung lúc chưa phóng to cũng về chỗ cũ");

        let c = Custom { w: Dim::Percent(50.0), h: Dim::Percent(100.0), pos: 2, ..Custom::new(1, "x".into()) };
        run(h, &Act::Custom(c), o).unwrap();
        assert_eq!(visible(h).r, a.r);
        assert_eq!(go(h, Cmd::Restore, o), first);

        // Qua đủ các màn hình thì về chỗ đầu
        let n = displays().len();
        if n > 1 {
            go(h, Cmd::LeftHalf, o);
            let there = go(h, Cmd::NextDisplay, o);
            assert_ne!(area(h), a);
            assert_eq!(there.rect.l, area(h).l);
            for _ in 1..n { go(h, Cmd::NextDisplay, o); }
            assert_eq!(area(h), a);
        }
        unsafe { let _ = DestroyWindow(h); }
    }
    #[test]
    #[ignore]
    fn real_stubborn_and_fixed_windows_align() {
        let o = Opts::default();
        let h = window(w!("VutTestStubborn"), WS_OVERLAPPEDWINDOW);
        let a = area(h);
        let r = go(h, Cmd::LastThird, o).rect;
        assert_eq!(r.r, a.r);
        assert!(r.w() > a.w() / 3 || a.w() > 3000, "{r:?}");
        unsafe { let _ = DestroyWindow(h); }

        let h = window(w!("VutTestFixed"), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU);
        let first = frame(h).rect;
        let r = go(h, Cmd::BottomRight, o).rect;
        assert_eq!((r.w(), r.h(), r.r, r.b), (first.w(), first.h(), a.r, a.b));
        assert!(!go(h, Cmd::Maximize, o).max);
        unsafe { let _ = DestroyWindow(h); }
    }
    #[test]
    #[ignore]
    fn real_skipped_windows() {
        let h = window(w!("VutTestPopup"), WS_POPUP);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
            let r = i.rcMonitor;
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_NOZORDER);
        }
        assert_eq!(run(h, &Act::Cmd(Cmd::LeftHalf), Opts::default()), Err(Fail::Fullscreen));
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
            assert!(!usable(h));
            assert!(!usable(FindWindowW(w!("Shell_TrayWnd"), None).unwrap()));
            let _ = DestroyWindow(h);
        }
    }
}
