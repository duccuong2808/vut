#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
//! Vụt — launcher native cho Windows.

#[cfg(windows)]
mod ext;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod win;

#[cfg(not(windows))]
fn main() {
    eprintln!("Vụt chỉ chạy trên Windows. Phần lõi test được bằng `cargo test --lib`.");
}

#[cfg(windows)]
fn main() {
    use ext::{Shared, Tab, Usage};
    use std::{cell::{Cell, RefCell}, path::PathBuf, rc::Rc};
    use vut_core::{config::{write_atomic, Config}, rates::Rates, store::{Store, Vault}};
    use win::{shell, sys, w};
    use windows::{core::PCWSTR, Win32::{Foundation::*, System::Threading::CreateMutexW, UI::{HiDpi::*, WindowsAndMessaging::*}}};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let background = args.iter().any(|a| a == "--background");
    let tab = [(Tab::Clip, "--clipboard"), (Tab::Calc, "--calc"), (Tab::Notes, "--notes"), (Tab::Settings, "--settings"), (Tab::Files, "--files")]
        .into_iter().find(|t| args.iter().any(|a| a == t.1)).map_or(Tab::All, |t| t.0);

    unsafe {
        // Chỉ một bản chạy; lần mở sau chỉ gọi bản đang chạy hiện lên.
        let _mutex = CreateMutexW(None, false, PCWSTR(w("Local\\Vut.SingleInstance").as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(PCWSTR(w("VutLauncher").as_ptr()), None) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(h), ui::app::WM_SHOW, WPARAM(tab as usize), LPARAM(0));
            }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    shell::com();

    let data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Vut");
    let _ = std::fs::create_dir_all(&data);
    let first = !data.join("config.ini").exists();
    let config = Config::load(data.join("config.ini"));

    vut_core::i18n::set(config.get("lang", "en"));

    // Khoá mã hoá lịch sử, niêm phong bằng DPAPI của tài khoản Windows.
    let kp = data.join("key.bin");
    let key: [u8; 32] = std::fs::read(&kp).ok().and_then(|b| sys::dpapi(&b, false)).and_then(|b| b.try_into().ok()).unwrap_or_else(|| {
        let mut k = [0u8; 32];
        sys::random(&mut k);
        if let Some(s) = sys::dpapi(&k, true) {
            let _ = write_atomic(&kp, &s);
        }
        k
    });
    let store = Store::open(data.join("clipboard"), Vault::new(&key, sys::random), config.int("clip_max", 500).max(1) as usize, config.int("clip_days", 30), win::now());
    let rates = std::fs::read_to_string(data.join("rates.txt")).ok().and_then(|s| Rates::from_text(&s)).unwrap_or_default();
    let sh = Rc::new(Shared {
        usage: RefCell::new(Usage::load(data.join("usage.tsv"))),
        aliases: RefCell::new(vut_core::alias::Aliases::load(data.join("aliases.tsv"))),
        config: RefCell::new(config),
        store: RefCell::new(store),
        rates: RefCell::new(rates),
        rates_busy: Cell::new(false),
        apps: RefCell::default(),
        files: RefCell::default(),
        whole: RefCell::default(),
        installed: RefCell::default(),
        selection: RefCell::default(),
        hotkey_fail: RefCell::default(),
        data,
    });
    if first {
        sh.config.borrow_mut().set("clip_ignore", "KeePass.exe,KeePassXC.exe");
    }
    if ui::app::create(sh).is_err() {
        return;
    }
    ui::app::trim_later();
    if !background {
        if first {
            // Lần đầu: mở hướng dẫn để người dùng biết bắt đầu từ đâu
            ui::app::exec(vec![ext::Op::Guide]);
        } else {
            ui::app::show(tab);
        }
    }
    unsafe {
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    ui::shutdown();
}
