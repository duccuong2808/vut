//! Đường truyền tới Arke đang chạy: named pipe của chính nó, cùng thứ mà `arke.exe --api` dùng.
//! Gọi `arke.exe` mất khoảng 0,7 giây mỗi lần vì phải khởi động tiến trình; hỏi thẳng chỉ vài ms.
//! Arke chỉ hứa giữ nguyên JSON, không hứa cách gói tin: có gì không khớp thì coi như không có Arke.
use super::engine::connect;
use std::{io::{Read, Write}, os::windows::io::AsRawHandle, path::PathBuf};
use vut_core::{arke, files::{self, Entry}};
use windows::Win32::{
    Foundation::{ERROR_MORE_DATA, HANDLE},
    Storage::FileSystem::SECURITY_IDENTIFICATION,
    System::{Pipes::{SetNamedPipeHandleState, PIPE_READMODE_MESSAGE}, RemoteDesktop::ProcessIdToSessionId},
};

/// Chạy ở thread phụ. None = không có Arke, hoặc nó không trả lời được.
pub fn search(q: &str, limit: usize) -> Option<Vec<Entry>> {
    let hits = arke::parse(&ask(&pipe_name(), &arke::request(q, limit))?)?;
    // Chỉ mục của Arke chỉ có tên; đọc thêm ngày sửa, và bỏ file vừa bị xoá
    Some(hits.into_iter().filter_map(|h| {
        let p = PathBuf::from(h.path);
        let m = std::fs::metadata(&p).ok()?;
        Entry::new(p, m.is_dir(), if m.is_dir() { 0 } else { m.len() }, files::mtime(&m))
    }).collect())
}

/// Tên pipe của bản Arke cài thường (bản portable dùng tên khác).
pub fn pipe_name() -> String {
    let mut session = 0;
    unsafe { let _ = ProcessIdToSessionId(std::process::id(), &mut session); }
    format!("arke.{session}.{}", std::env::var("USERNAME").unwrap_or_default())
}

/// Gửi một gói, đọc trọn một gói trả lời.
fn ask(name: &str, msg: &[u8]) -> Option<String> {
    // Mức IDENTIFICATION: bên kia chỉ xem được ta là ai, không mượn quyền được
    let mut f = connect(name, SECURITY_IDENTIFICATION.0)?;
    unsafe { SetNamedPipeHandleState(HANDLE(f.as_raw_handle()), Some(&PIPE_READMODE_MESSAGE), None, None).ok()?; }
    f.write_all(msg).ok()?;
    let (mut out, mut buf) = (vec![], vec![0u8; 64 << 10]);
    loop {
        match f.read(&mut buf) {
            Ok(n) => {
                out.extend(&buf[..n]);
                return String::from_utf8(out).ok();
            }
            // Bộ đệm đã đầy mà gói chưa hết
            Err(e) if e.raw_os_error() == Some(ERROR_MORE_DATA.0 as i32) => out.extend(&buf),
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_arke_is_none() {
        assert!(ask("vut-test-no-such-pipe", b"x").is_none());
    }
    /// Cần Arke đang chạy và đã lập xong chỉ mục.
    #[test]
    #[ignore]
    fn asks_the_running_arke() {
        for _ in 0..5 {
            let t = std::time::Instant::now();
            let v = search("notepad.exe", 50).expect("Arke không trả lời");
            println!("{} kết quả, {:?}", v.len(), t.elapsed());
            assert!(v.iter().any(|e| e.name().eq_ignore_ascii_case("notepad.exe") && e.size > 0 && e.mtime > 0));
        }
        assert!(search("zz\"qq\\xx", 50).unwrap().is_empty());
        assert!(search("tag:x", 50).is_none(), "Arke báo lỗi");
        // Câu trả lời dài hơn một lần đọc
        let s = ask(&pipe_name(), &arke::request("a", 1000)).unwrap();
        assert!(s.len() > 64 << 10, "{}", s.len());
        assert_eq!(arke::parse(&s).unwrap().len(), 1000);
    }
}
