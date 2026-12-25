//! Tìm toàn máy qua phần mềm có sẵn chỉ mục: chọn đường truyền, và xem phần mềm nào đã cài, đang chạy.
//! Không có phần mềm nào thì mọi hàm ở đây chỉ trả về "không có", không báo lỗi.
use super::{arke, everything, now, packages, sys, w};
use std::{fs::{File, OpenOptions}, io::{Read, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, sync::Mutex, time::{Duration, Instant}};
use vut_core::{engine::{self, Engine, State}, files::{self, Entry}, goz};
use windows::{
    core::{BOOL, PCWSTR},
    Win32::{
        Foundation::{ERROR_PIPE_BUSY, ERROR_SEM_TIMEOUT, GetLastError, HANDLE},
        Security::{GetKernelObjectSecurity, GetSecurityDescriptorOwner, IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID},
        Storage::FileSystem::SECURITY_ANONYMOUS,
        System::{Pipes::WaitNamedPipeW, Registry::HKEY_LOCAL_MACHINE},
    },
};

const LIMIT: usize = 50;
/// goz và Everything không xếp theo độ khớp: lấy nhiều hơn rồi tự chọn ra `LIMIT` mục.
const FETCH: usize = 1000;
const GOZ: &str = "goz-v1";

/// Chạy ở thread phụ. None = phần mềm đó không chạy, hoặc không trả lời được.
pub fn search(e: Engine, q: &str) -> Option<Vec<Entry>> {
    let v = match e {
        Engine::Arke => return arke::search(q, LIMIT),
        Engine::Goz => ask_goz(GOZ, &goz::request(&engine::query(q), FETCH))?,
        Engine::Everything => everything::search(&engine::query(q), FETCH)?,
    };
    let mut v = engine::rank(q, v, LIMIT, now());
    for e in v.iter_mut().filter(|e| e.mtime == 0 && !e.dir) {
        e.mtime = std::fs::metadata(e.path()).map_or(0, |m| files::mtime(&m));
    }
    Some(v)
}

pub(super) fn connect(name: &str, qos: u32) -> Option<File> {
    for _ in 0..10 {
        match OpenOptions::new().read(true).write(true).security_qos_flags(qos).open(format!(r"\\.\pipe\{name}")) {
            Ok(f) => return Some(f),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return None,
        }
    }
    None
}

fn ask_goz(name: &str, msg: &[u8]) -> Option<Vec<Entry>> {
    let mut f = connect(name, SECURITY_ANONYMOUS.0)?;
    // Tên pipe này ai tạo trước cũng được; goz thật là dịch vụ hệ thống
    if !by_system(&f) {
        return None;
    }
    f.write_all(msg).ok()?;
    let mut n = [0; 4];
    f.read_exact(&mut n).ok()?;
    let n = u32::from_le_bytes(n);
    let mut b = vec![0; (n <= goz::MAX_FRAME).then_some(n as usize)?];
    f.read_exact(&mut b).ok()?;
    goz::parse(&b)
}

/// Pipe do hệ thống hoặc quản trị viên tạo ra.
fn by_system(f: &File) -> bool {
    let mut b = [0u64; 64]; // u64 để bộ mô tả bảo mật được căn đúng
    let (sd, mut n) = (PSECURITY_DESCRIPTOR(b.as_mut_ptr() as _), 0);
    let (mut owner, mut default) = (PSID::default(), BOOL(0));
    unsafe {
        GetKernelObjectSecurity(HANDLE(f.as_raw_handle()), OWNER_SECURITY_INFORMATION.0, Some(sd), size_of_val(&b) as u32, &mut n).is_ok()
            && GetSecurityDescriptorOwner(sd, &mut owner, &mut default).is_ok()
            && !owner.is_invalid()
            && [WinLocalSystemSid, WinBuiltinAdministratorsSid].iter().any(|k| IsWellKnownSid(owner, *k).as_bool())
    }
}

/// Có ai đang mở pipe tên này không; chỉ hỏi Windows, không kết nối.
fn pipe_exists(name: &str) -> bool {
    unsafe { WaitNamedPipeW(PCWSTR(w(&format!(r"\\.\pipe\{name}")).as_ptr()), 1).as_bool() || GetLastError() == ERROR_SEM_TIMEOUT }
}

fn service(name: &str) -> bool {
    sys::reg_text(HKEY_LOCAL_MACHINE, &format!("SYSTEM\\CurrentControlSet\\Services\\{name}"), "ImagePath").is_some()
}

/// Tình trạng của từng phần mềm, theo thứ tự `Engine::ALL`. Cửa sổ Cài đặt gọi ở mỗi lần vẽ, nên nhớ lại 2 giây.
pub fn states() -> [State; 3] {
    static LAST: Mutex<Option<(Instant, [State; 3])>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    match *last {
        Some((t, v)) if t.elapsed() < Duration::from_secs(2) => v,
        _ => last.insert((Instant::now(), look())).1,
    }
}

fn look() -> [State; 3] {
    let apps = packages::names();
    Engine::ALL.map(|e| {
        let running = match e {
            Engine::Arke => pipe_exists(&arke::pipe_name()),
            Engine::Goz => pipe_exists(GOZ),
            Engine::Everything => everything::window().is_some(),
        };
        if running {
            State::Running
        } else if service(e.name()) || apps.iter().any(|a| e.is_app(&a.0, &a.1)) {
            State::Stopped
        } else {
            State::Missing
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX}, System::Pipes::{CreateNamedPipeW, PIPE_TYPE_BYTE}};

    #[test]
    fn missing_pipe_is_none() {
        assert!(!pipe_exists("vut-test-no-such-pipe"));
        assert!(ask_goz("vut-test-no-such-pipe", b"x").is_none());
        assert!(!service("vut-test-no-such-service"));
    }
    /// Một chương trình thường chiếm tên pipe của goz không đọc được từ khoá.
    #[test]
    fn a_pipe_made_by_a_normal_user_gets_no_question() {
        // Tài khoản quản trị thật (không qua UAC) tạo pipe thì chủ là nhóm quản trị: khi đó pipe đáng tin
        let name = format!("vut-test-{}", std::process::id());
        let h = unsafe { CreateNamedPipeW(PCWSTR(w(&format!(r"\\.\pipe\{name}")).as_ptr()), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE, 1, 4096, 4096, 0, None) };
        let mut server = unsafe { <File as std::os::windows::io::FromRawHandle>::from_raw_handle(h.0) };
        assert!(pipe_exists(&name));
        let t = std::thread::spawn({ let name = name.clone(); move || ask_goz(&name, b"secret").is_none() });
        let (mut got, mut buf) = (Vec::<u8>::new(), [0; 64]);
        while !t.is_finished() && got.is_empty() {
            match server.read(&mut buf) {
                Ok(n) => got.extend(&buf[..n]),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        drop(server);
        assert_eq!(got, b"");
        assert!(t.join().unwrap());
    }
    #[test]
    fn states_are_quick_enough_for_painting() {
        states();
        let t = Instant::now();
        for _ in 0..1000 { states(); }
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
    }

    /// Cần dịch vụ goz đang chạy.
    #[test]
    #[ignore]
    fn asks_the_running_goz() {
        let t = Instant::now();
        println!("{:?} {:?}", look(), t.elapsed());
        assert_eq!(look()[1], State::Running);
        for q in ["a", "re", "report", "notepad.exe", "ext:pdf", "don hang", "vut"] {
            let mut took = vec![];
            let mut v = vec![];
            for _ in 0..5 {
                let t = Instant::now();
                v = search(Engine::Goz, q).expect("goz không trả lời");
                took.push(t.elapsed());
            }
            took.sort();
            println!("## {q}: {} kết quả, {:?}", v.len(), took[2]);
            for e in v.iter().take(6) { println!("   {}", e.path_str()); }
            assert!(!v.is_empty() || q == "don hang");
            assert!(v.iter().all(|e| !e.path_str().to_lowercase().contains("\\winsxs\\")));
        }
        assert!(search(Engine::Goz, "zz\"qq\\xx").unwrap().is_empty());
    }
}
