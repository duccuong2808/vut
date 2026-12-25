//! Registry, DPAPI, hotkey, thông tin tiến trình, gửi phím.
use super::{from_w, w};
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS, HLOCAL, HWND},
        Security::Cryptography::*,
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
            Registry::*,
            Threading::*,
        },
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetWindowThreadProcessId},
    },
};

pub fn random(b: &mut [u8]) {
    unsafe {
        BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().expect("BCryptGenRandom");
    }
}

/// DPAPI: chỉ tài khoản Windows này giải mã được.
pub fn dpapi(data: &[u8], seal: bool) -> Option<Vec<u8>> {
    unsafe {
        let i = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as _ };
        let mut o = CRYPT_INTEGER_BLOB::default();
        if seal {
            CryptProtectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?;
        } else {
            CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?;
        }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(o.pbData as _)));
        Some(v)
    }
}

pub fn exe_name(h: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        from_w(&b).rsplit('\\').next().map(|s| s.to_string())
    }
}

/// (private bytes, working set) tính bằng MB.
pub fn memory() -> (f64, f64) {
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, n);
        (m.PrivateUsage as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0)
    }
}

pub fn light_theme() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    let k = w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let name = w("AppsUseLightTheme");
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) == ERROR_SUCCESS && v == 1 }
}

/// Giá trị chuỗi trong khoá con `sub` của `h` (biến môi trường đã được thay).
pub fn reg_text(h: HKEY, sub: &str, name: &str) -> Option<String> {
    let (k, v) = (w(sub), w(name));
    let get = |b: Option<*mut core::ffi::c_void>, n: &mut u32| unsafe { RegGetValueW(h, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ, None, b, Some(n)) == ERROR_SUCCESS };
    let mut n = 0;
    if !get(None, &mut n) {
        return None;
    }
    let mut b = vec![0u16; n as usize / 2 + 1];
    n = b.len() as u32 * 2;
    get(Some(b.as_mut_ptr() as _), &mut n).then(|| from_w(&b))
}
pub fn reg_number(h: HKEY, sub: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(h, PCWSTR(w(sub).as_ptr()), PCWSTR(w(name).as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) == ERROR_SUCCESS }.then_some(v)
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(w(RUN).as_ptr()), PCWSTR(w("Vut").as_ptr()), RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}
pub fn set_autostart(on: bool) -> bool {
    unsafe {
        let (k, n) = (w(RUN), w("Vut"));
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())) == ERROR_SUCCESS;
        }
        let Ok(exe) = std::env::current_exe() else { return false };
        let v = w(&format!("\"{}\" --background", exe.display()));
        RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32) == ERROR_SUCCESS
    }
}

const KEYS: &[(&str, u16)] = &[
    ("Space", 0x20), ("Tab", 0x09), ("Enter", 0x0D), ("Backspace", 0x08), ("Insert", 0x2D), ("Delete", 0x2E),
    ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22), ("Left", 0x25), ("Up", 0x26),
    ("Right", 0x27), ("Down", 0x28), (";", 0xBA), ("=", 0xBB), (",", 0xBC), ("-", 0xBD), (".", 0xBE),
    ("/", 0xBF), ("`", 0xC0), ("[", 0xDB), ("\\", 0xDC), ("]", 0xDD), ("'", 0xDE),
];
pub fn key_name(vk: u16) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_string()),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => KEYS.iter().find(|k| k.1 == vk).map(|k| k.0.to_string()),
    }
}
pub fn parse_hotkey(s: &str) -> Option<(HOT_KEY_MODIFIERS, u16)> {
    let mut m = HOT_KEY_MODIFIERS(0);
    let mut vk = None;
    for p in s.split('+').map(str::trim) {
        match p {
            "Ctrl" => m |= MOD_CONTROL,
            "Alt" => m |= MOD_ALT,
            "Shift" => m |= MOD_SHIFT,
            "Win" => m |= MOD_WIN,
            _ => vk = (0x08..=0xDE).find(|v| key_name(*v).as_deref() == Some(p)),
        }
    }
    Some((m, vk?))
}
pub fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}
/// Tổ hợp đang được nhấn, None nếu chưa hợp lệ làm hotkey.
pub fn pressed_combo(vk: u16) -> Option<String> {
    let name = key_name(vk)?;
    let mut s = String::new();
    for (k, n) in [(VK_CONTROL, "Ctrl+"), (VK_MENU, "Alt+"), (VK_SHIFT, "Shift+")] {
        if down(k) {
            s += n;
        }
    }
    if down(VK_LWIN) || down(VK_RWIN) {
        s += "Win+";
    }
    let only_shift = s.is_empty() || s == "Shift+";
    (!only_shift || (0x70..=0x87).contains(&vk)).then(|| s + &name)
}

/// Ctrl+V vào cửa sổ đang focus.
pub fn send_paste() {
    send_chord(&[VK_CONTROL, VK_V], false);
}
/// Nhấn một tổ hợp phím, nhả các phím bổ trợ người dùng còn giữ trước.
/// `again`: xong thì coi như chúng vẫn được giữ, để bấm phím tắt lần nữa mà không phải nhả tay.
pub fn send_chord(keys: &[VIRTUAL_KEY], again: bool) {
    let key = |vk: VIRTUAL_KEY, up: bool| {
        // Mũi tên và phím Win nằm ở phần mở rộng của bàn phím, thiếu cờ này thì thành phím số
        let ext = if matches!(vk, VK_LEFT | VK_RIGHT | VK_LWIN | VK_RWIN | VK_RCONTROL | VK_RMENU) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: ext | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
        }
    };
    let held: Vec<VIRTUAL_KEY> = [VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN]
        .into_iter().filter(|k| unsafe { GetAsyncKeyState(k.0 as i32) < 0 }).collect();
    // Phím không gán cho gì: nhả Alt hoặc Win ngay sau nó thì không bật menu
    let mask = VIRTUAL_KEY(0xE8);
    let mut v = vec![];
    if !held.is_empty() {
        v.extend([key(mask, false), key(mask, true)]);
    }
    v.extend(held.iter().map(|k| key(*k, true)));
    v.extend(keys.iter().map(|k| key(*k, false)));
    v.extend(keys.iter().rev().map(|k| key(*k, true)));
    if again && !held.is_empty() {
        v.extend(held.iter().map(|k| key(*k, false)));
        v.extend([key(mask, false), key(mask, true)]);
    }
    unsafe {
        SendInput(&v, size_of::<INPUT>() as i32);
    }
}

/// Hiệu ứng làm mờ phía sau (API không công khai, có từ Windows 10 1803), dự phòng
/// khi Windows chưa hỗ trợ nền Acrylic chính thức.
/// state: 0 tắt, 3 = ACCENT_ENABLE_BLURBEHIND, 4 = ACCENT_ENABLE_ACRYLICBLURBEHIND; color: AABBGGRR.
pub fn accent_blur(h: HWND, state: u32, color: u32) {
    #[repr(C)]
    struct Accent { state: u32, flags: u32, color: u32, anim: u32 }
    #[repr(C)]
    struct Data { attr: u32, data: *mut core::ffi::c_void, size: usize }
    type F = unsafe extern "system" fn(HWND, *mut Data) -> i32;
    unsafe {
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        let Ok(m) = GetModuleHandleW(PCWSTR(w("user32.dll").as_ptr())) else { return };
        let Some(p) = GetProcAddress(m, windows::core::s!("SetWindowCompositionAttribute")) else { return };
        let f: F = std::mem::transmute(p);

        // flags 2: dùng màu `color` làm lớp phủ
        let mut a = Accent { state, flags: if state == 4 { 2 } else { 0 }, color, anim: 0 };
        let mut d = Data { attr: 19 /* WCA_ACCENT_POLICY */, data: &mut a as *mut _ as _, size: size_of::<Accent>() };
        f(h, &mut d);
    }
}

/// Trả bộ nhớ không dùng cho Windows khi cửa sổ đã ẩn: gom vùng trống của heap,
/// rồi đẩy các trang khỏi working set (trang cần lại được nạp lại khi mở, rất nhanh).
pub fn trim_memory() {
    unsafe {
        use windows::Win32::System::Memory::{GetProcessHeap, HeapCompact, HEAP_FLAGS};
        if let Ok(h) = GetProcessHeap() {
            HeapCompact(h, HEAP_FLAGS(0));
        }
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
