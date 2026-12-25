//! Đọc text đang bôi đen ở ứng dụng khác bằng UI Automation (API của trình đọc màn hình).
//! Không gửi phím, không đụng tới clipboard. App không hỗ trợ thì coi như không chọn gì.
use super::Msg;
use std::{sync::{atomic::{AtomicU32, Ordering}, mpsc::sync_channel}, time::{Duration, Instant}};
use vut_core::selection::{clean, MAX};
use windows::{core::Interface, Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::{Com::*, Threading::GetCurrentProcessId},
    UI::{Accessibility::*, WindowsAndMessaging::*},
}};

/// App đích bị treo thì mỗi lời gọi bỏ cuộc sau ngần này ms.
const TIMEOUT: u32 = 500;
/// Phần tử đang focus thường nằm sâu trong vùng văn bản (trang web): đi ngược lên tối đa ngần này cấp.
const DEPTH: usize = 16;

static SEQ: AtomicU32 = AtomicU32::new(0);

/// Lần đọc này có còn là lần mới nhất không.
pub fn latest(id: u32) -> bool {
    SEQ.load(Ordering::Relaxed) == id
}

/// Gọi trước khi Vụt chiếm focus. Chờ tối đa `wait`; app trả lời chậm hơn thì kết quả đến sau qua `Msg::Selection`.
pub fn capture(wait: Duration) -> Option<String> {
    let id = SEQ.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    // Ghi lại ô đang focus ngay bây giờ: app trả lời chậm thì lúc đó focus đã sang Vụt
    let focus = unsafe {
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        // Cửa sổ của chính Vụt: UI thread đang chờ ở đây nên không trả lời được
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let _ = GetGUIThreadInfo(thread, &mut g);
        g.hwndFocus.0 as isize
    };
    let (tx, rx) = sync_channel(0);
    std::thread::spawn(move || {
        let text = unsafe {
            let h = HWND(focus as _);
            if is_edit(h) {
                edit(h).and_then(|t| clean(&t))
            } else {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() { return; }
                let t = read();
                CoUninitialize();
                t
            }
        };
        // Hết giờ chờ: đầu nhận đã đóng, chuyển sang gửi như tin nhắn thường
        if let Err(e) = tx.send(text) {
            if let Some(t) = e.0 { super::send(Msg::Selection(id, t)); }
        }
    });
    rx.recv_timeout(wait).ok().flatten()
}

/// Mọi đối tượng COM được thả trước khi hàm trả về.
unsafe fn read() -> Option<String> {
    let start = Instant::now();
    let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
    if let Ok(u) = ui.cast::<IUIAutomation2>() {
        let _ = u.SetConnectionTimeout(TIMEOUT);
        let _ = u.SetTransactionTimeout(TIMEOUT);
    }
    let mut el = ui.GetFocusedElement().ok()?;
    // Đọc chậm quá thì focus đã là ô tìm kiếm của Vụt
    if el.CurrentProcessId().ok()? as u32 == GetCurrentProcessId() || el.CurrentIsPassword().is_ok_and(|p| p.as_bool()) {
        return None;
    }
    let walk = ui.ControlViewWalker().ok()?;
    for _ in 0..DEPTH {
        if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            return selected(&p);
        }
        if start.elapsed() > Duration::from_millis(TIMEOUT as u64 * 2) {
            return None;
        }
        el = walk.GetParentElement(&el).ok()?;
    }
    None
}

/// Ô nhập Windows chuẩn, kể cả trong app WinForms (`WindowsForms10.EDIT.…`), vốn không có TextPattern.
unsafe fn is_edit(h: HWND) -> bool {
    let mut b = [0u16; 128];
    let n = GetClassNameW(h, &mut b) as usize;
    let class = String::from_utf16_lossy(&b[..n]).to_ascii_uppercase();
    // RichEdit đếm xuống dòng khác với WM_GETTEXT nên không cắt được theo cách này
    class.split('.').any(|p| p == "EDIT")
}

/// Hỏi thẳng ô nhập chuẩn, không cần UI Automation nên app trả lời chậm vẫn đọc đúng ô.
unsafe fn edit(h: HWND) -> Option<String> {
    if GetWindowLongW(h, GWL_STYLE) & ES_PASSWORD != 0 {
        return None;
    }
    let ask = |m: u32, w: usize, l: isize| {
        let mut r = 0usize;
        (SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, TIMEOUT, Some(&mut r)).0 != 0).then_some(r)
    };
    // Vị trí đầu, cuối là hai nửa 16 bit; -1 nếu vượt quá 65535
    let r = ask(0x00B0 /* EM_GETSEL */, 0, 0)? as u32;
    let (s, e) = ((r & 0xFFFF) as usize, (r >> 16) as usize);
    if r == u32::MAX || s >= e {
        return None;
    }
    let mut buf = vec![0u16; e + 1];
    let n = ask(WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize)?;
    Some(String::from_utf16_lossy(buf.get(s..e.min(n))?))
}

unsafe fn selected(p: &IUIAutomationTextPattern) -> Option<String> {
    let v = p.GetSelection().ok()?;
    let mut out = String::new();
    for i in 0..v.Length().ok()? {
        // Xin dư một ít để biết là quá dài (`clean` sẽ bỏ), thay vì lặng lẽ cắt bớt
        let t = v.GetElement(i).ok()?.GetText(MAX as i32 * 2 + 1).ok()?.to_string();
        if i > 0 { out.push('\n'); }
        out += &t;
        if out.len() > MAX * 8 { return None; }
    }
    clean(&out)
}
