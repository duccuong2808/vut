//! Hỏi Everything đang chạy bằng `WM_COPYDATA`, cách mà mọi bản từ 1.4 đều hiểu.
//! Everything trả lời bằng cách gửi lại một `WM_COPYDATA` cho cửa sổ ẩn của ta.
use super::w;
use std::{cell::RefCell, time::{Duration, Instant}};
use vut_core::{everything as ipc, files::Entry};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW},
        UI::WindowsAndMessaging::*,
    },
};

/// Bản 1.5 alpha chạy song song với 1.4 nên dùng tên riêng.
const CLASSES: [&str; 2] = ["EVERYTHING_TASKBAR_NOTIFICATION", "EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)"];
const QUERY2: usize = 18;
const IS_FAST_SORT: usize = 410;
/// `dwData` của câu trả lời, do ta đặt.
const REPLY: usize = 0x5655_5431;
const WAIT: Duration = Duration::from_secs(3);

thread_local!(static ANSWER: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) });

pub fn window() -> Option<HWND> {
    CLASSES.iter().find_map(|c| find(c))
}
fn find(class: &str) -> Option<HWND> {
    unsafe { FindWindowW(PCWSTR(w(class).as_ptr()), None).ok() }
}

/// Chạy ở thread phụ. None = Everything không chạy hoặc không trả lời.
pub fn search(q: &str, limit: usize) -> Option<Vec<Entry>> {
    ask(window()?, q, limit)
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_COPYDATA && lp.0 != 0 {
            let d = &*(lp.0 as *const COPYDATASTRUCT);
            if d.dwData != REPLY || d.lpData.is_null() {
                return LRESULT(0);
            }
            let b = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize).to_vec();
            ANSWER.with(|a| *a.borrow_mut() = Some(b));
            return LRESULT(1);
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

fn ask(to: HWND, q: &str, limit: usize) -> Option<Vec<Entry>> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = w("VutEverything");
        // Lần thứ hai trở đi báo lỗi "đã có": không sao
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() });
        let me = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(class.as_ptr()), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None).ok()?;
        ANSWER.take();
        // Vụt chạy bằng quyền quản trị thì Windows chặn tin từ Everything chạy quyền thường
        let _ = ChangeWindowMessageFilterEx(me, WM_COPYDATA, MSGFLT_ALLOW, None);
        let r = send(to, me, q, limit).and_then(|_| wait());
        let _ = DestroyWindow(me);
        ipc::parse(&r?)
    }
}

unsafe fn send(to: HWND, me: HWND, q: &str, limit: usize) -> Option<()> {
    unsafe {
        let call = |m, wp, lp| {
            let mut r = 0;
            (SendMessageTimeoutW(to, m, WPARAM(wp), LPARAM(lp), SMTO_ABORTIFHUNG, WAIT.as_millis() as u32, Some(&mut r)).0 != 0).then_some(r)
        };
        let dates = call(WM_USER, IS_FAST_SORT, ipc::BY_DATE as isize)? != 0;
        let b = ipc::request(me.0 as usize as u32, REPLY as u32, q, limit as u32, dates);
        let d = COPYDATASTRUCT { dwData: QUERY2, cbData: b.len() as u32, lpData: b.as_ptr() as _ };
        (call(WM_COPYDATA, me.0 as usize, &d as *const _ as isize)? != 0).then_some(())
    }
}

/// Chờ câu trả lời; Windows gọi `proc` trong lúc ta lấy message.
unsafe fn wait() -> Option<Vec<u8>> {
    let end = Instant::now() + WAIT;
    loop {
        if let Some(b) = ANSWER.take() {
            return Some(b);
        }
        let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
        if left == 0 {
            return None;
        }
        unsafe {
            MsgWaitForMultipleObjectsEx(None, left, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything giả: nhận câu hỏi thật, trả lời đúng định dạng trong `everything_ipc.h`.
    /// Từ khoá "im" thì nhận mà không trả lời; "sai" thì từ chối.
    unsafe extern "system" fn fake(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_USER => LRESULT((wp.0 == IS_FAST_SORT && lp.0 == 14) as isize),
                WM_COPYDATA => {
                    let d = &*(lp.0 as *const COPYDATASTRUCT);
                    let b = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
                    let n = |i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
                    let q = String::from_utf16(&b[28..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap();
                    assert_eq!((d.dwData, n(4), n(5), n(6)), (18, 7, 0x44, 14));
                    let q = q.trim_end_matches('\0');
                    if q == "sai" { return LRESULT(0); }
                    if q == "im" { return LRESULT(1); }
                    let name = format!("D:\\{q}.txt");
                    let mut r: Vec<u8> = [1, 1, 0, 0x44, 14, 0, 28, name.encode_utf16().count() as u32].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
                    r.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
                    r.extend(((1_707_541_200u64 + 11_644_473_600) * 10_000_000).to_le_bytes());
                    let back = COPYDATASTRUCT { dwData: n(1) as usize, cbData: r.len() as u32, lpData: r.as_ptr() as _ };
                    SendMessageW(HWND(n(0) as usize as _), WM_COPYDATA, Some(WPARAM(h.0 as usize)), Some(LPARAM(&back as *const _ as isize)));
                    LRESULT(1)
                }
                _ => DefWindowProcW(h, m, wp, lp),
            }
        }
    }

    #[test]
    fn asks_a_window_that_speaks_the_everything_protocol() {
        let (tx, rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || unsafe {
            let class = w("VutTestFakeEverything");
            let inst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(fake), hInstance: inst, lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() });
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(class.as_ptr()), None, WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(inst), None).unwrap();
            tx.send(windows::Win32::System::Threading::GetCurrentThreadId()).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
            let _ = DestroyWindow(h);
        });
        let id = rx.recv().unwrap();
        let to = find("VutTestFakeEverything").unwrap();
        for q in ["báo cáo", "đơn"] {
            let v = ask(to, q, 7).unwrap();
            assert_eq!(v.iter().map(|e| (e.path_str().to_string(), e.mtime)).collect::<Vec<_>>(), [(format!("D:\\{q}.txt"), 1_707_541_200)]);
        }
        assert!(ask(to, "sai", 7).is_none());
        let t = Instant::now();
        assert!(ask(to, "im", 7).is_none(), "không trả lời thì thôi chờ");
        assert!(t.elapsed() < WAIT * 2);
        unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)).unwrap(); }
        server.join().unwrap();
        assert!(ask(to, "x", 7).is_none(), "đã thoát");
    }
}
