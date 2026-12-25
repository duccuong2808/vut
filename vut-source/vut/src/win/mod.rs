pub mod arke;
pub mod clip;
pub mod engine;
pub mod everything;
pub mod http;
pub mod packages;
pub mod select;
pub mod shell;
pub mod sys;
pub mod winman;

use vut_core::i18n::{code, tr};
use std::sync::{Mutex, atomic::{AtomicIsize, Ordering}};
use windows::Win32::{
    Foundation::{HWND, LPARAM, SYSTEMTIME, WPARAM},
    System::SystemInformation::GetLocalTime,
    System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

/// Chuỗi UTF-16 có NUL cuối.
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn from_w(s: &[u16]) -> String {
    let n = s.iter().position(|c| *c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// BGRA premultiplied, từ trên xuống.
pub struct Pixmap {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// Kết quả từ thread phụ gửi về UI thread.
pub enum Msg {
    Pix(String, Option<Pixmap>),
    Rates(Option<vut_core::rates::Rates>),
    Apps(Vec<shell::App>),
    Files(Vec<vut_core::files::Entry>),
    /// Phần mềm tìm toàn máy trả lời cho từ khoá này; rỗng nếu nó không chạy.
    Whole(vut_core::engine::Engine, String, Vec<vut_core::files::Entry>),
    Installed(Vec<vut_core::uninstall::Entry>),
    /// Gói Store vừa gỡ xong: tên, có thành công không.
    Removed(String, bool),
    Image { png: Vec<u8>, w: u32, h: u32, hash: u64, source: String },
    /// Text đang bôi đen, đến muộn hơn lúc cửa sổ hiện (lần đọc thứ mấy, nội dung).
    Selection(u32, String),
}

pub const WM_WAKE: u32 = WM_APP + 1;
static QUEUE: Mutex<Vec<Msg>> = Mutex::new(Vec::new());
static MAIN: AtomicIsize = AtomicIsize::new(0);

pub fn set_main(h: HWND) {
    MAIN.store(h.0 as isize, Ordering::Relaxed);
}
pub fn main_hwnd() -> HWND {
    HWND(MAIN.load(Ordering::Relaxed) as _)
}
pub fn send(m: Msg) {
    QUEUE.lock().unwrap().push(m);
    unsafe {
        let _ = PostMessageW(Some(main_hwnd()), WM_WAKE, WPARAM(0), LPARAM(0));
    }
}
pub fn drain() -> Vec<Msg> {
    std::mem::take(&mut QUEUE.lock().unwrap())
}

fn local(unix: i64) -> SYSTEMTIME {
    let t = ((unix + 11644473600) * 10_000_000) as u64;
    let ft = windows::Win32::Foundation::FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut utc, mut loc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&ft, &mut utc);
        let _ = SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc);
    }
    loc
}

/// Giờ máy lệch bao nhiêu phút so với UTC (đã tính giờ mùa hè).
pub fn utc_offset_min() -> i32 {
    let n = now();
    let t = local(n);
    let j = vut_core::dates::jd(vut_core::dates::Ymd::new(t.wYear as i32, t.wMonth as u32, t.wDay as u32));
    let secs = (j - 2440588) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64;
    ((secs - n) as f64 / 60.0).round() as i32
}

pub fn time_label(unix: i64) -> String {
    let t = local(unix);
    let n = unsafe { GetLocalTime() };
    let hm = format!("{:02}:{:02}", t.wHour, t.wMinute);
    if (t.wYear, t.wMonth, t.wDay) == (n.wYear, n.wMonth, n.wDay) {
        hm
    } else {
        let day = if code() == "vi" {
            format!("{:02}/{:02}", t.wDay, t.wMonth)
        } else {
            let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{} {}", m[(t.wMonth as usize).clamp(1, 12) - 1], t.wDay)
        };
        if t.wYear == n.wYear { format!("{day}, {hm}") } else if code() == "vi" { format!("{day}/{}", t.wYear) } else { format!("{day}, {}", t.wYear) }
    }
}

/// Nhóm theo ngày cho danh sách.
pub fn day_section(unix: i64) -> &'static str {
    let key = |s: SYSTEMTIME| (s.wYear, s.wMonth, s.wDay);
    let (t, n) = (key(local(unix)), now());
    if t == key(local(n)) {
        tr("Today")
    } else if t == key(local(n - 86400)) {
        tr("Yesterday")
    } else if n - unix < 7 * 86400 {
        tr("This week")
    } else {
        tr("Older")
    }
}
