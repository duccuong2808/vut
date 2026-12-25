//! Ghi chú là file .md thường trong một thư mục, mở được bằng bất kỳ editor nào.
use crate::{config::write_atomic, i18n::tr};
use std::{fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone, Debug)]
pub struct Note {
    pub path: PathBuf,
    pub title: String,
    pub body: String,
    pub modified: i64,
}

const MAX_READ: u64 = 1024 * 1024;

pub fn mtime(p: &Path) -> i64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t: SystemTime| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

pub fn title_of(body: &str) -> String {
    let l = body.lines().map(|l| l.trim_start_matches(['#', '-', '*', '>', ' ', '\t']).trim()).find(|l| !l.is_empty()).unwrap_or("");
    let l = l.strip_prefix("[ ]").or(l.strip_prefix("[x]")).unwrap_or(l).trim();
    if l.is_empty() { tr("Empty note").into() } else { l.chars().take(80).collect() }
}

pub fn list(dir: &Path) -> Vec<Note> {
    let mut v: Vec<Note> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| matches!(f.path().extension().and_then(|e| e.to_str()), Some("md" | "txt")))
        .filter(|f| f.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_READ))
        .take(3000)
        .filter_map(|f| {
            let path = f.path();
            let body = read(&path)?;
            Some(Note { title: title_of(&body), modified: mtime(&path), body, path })
        })
        .collect();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

pub fn read(p: &Path) -> Option<String> {
    let b = fs::read(p).ok()?;
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
    Some(String::from_utf8_lossy(b).into_owned())
}

/// Tên file lấy từ tiêu đề lúc lưu lần đầu, sau đó giữ nguyên để link ngoài không gãy.
pub fn new_path(dir: &Path, body: &str) -> PathBuf {
    let mut stem: String = title_of(body)
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .take(60)
        .collect();
    stem = stem.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches('.').to_string();
    let up = stem.split('.').next().unwrap_or("").trim().to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&up.as_str())
        || (up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) && up.ends_with(|c: char| c.is_ascii_digit()));
    if stem.is_empty() || reserved {
        stem = format!("{} {stem}", tr("Note")).trim().into();
    }
    (1..).map(|i| dir.join(if i == 1 { format!("{stem}.md") } else { format!("{stem} ({i}).md") })).find(|p| !p.exists()).unwrap()
}

pub enum Saved {
    Ok(PathBuf, i64),
    /// File bị sửa từ bên ngoài: bản của mình được lưu riêng, không ghi đè.
    Conflict(PathBuf, i64),
}

/// `known`: mtime lúc đọc gần nhất. `path` None = ghi chú mới.
pub fn save(dir: &Path, path: Option<&Path>, known: i64, body: &str) -> std::io::Result<Saved> {
    let on_disk = path.map_or(0, mtime);
    let conflict = path.is_some() && on_disk != 0 && on_disk != known;
    let crlf = path.filter(|_| !conflict).and_then(read).is_some_and(|b| b.contains("\r\n"));
    let target = match path {
        Some(p) if !conflict => p.to_path_buf(),
        _ => new_path(dir, body),
    };
    let text = if crlf { body.replace('\n', "\r\n") } else { body.to_string() };
    write_atomic(&target, text.as_bytes())?;
    let t = mtime(&target);
    Ok(if conflict { Saved::Conflict(target, t) } else { Saved::Ok(target, t) })
}

/// Enter ở cuối dòng danh sách: trả về tiền tố cho dòng mới, hoặc Some("") nếu
/// mục đang trống (thoát danh sách). None = không phải danh sách.
pub fn continue_list(line: &str) -> Option<String> {
    let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let rest = &line[indent.len()..];
    for m in ["- [ ] ", "- [x] ", "- ", "* "] {
        if let Some(t) = rest.strip_prefix(m) {
            let m = if m == "- [x] " { "- [ ] " } else { m };
            return Some(if t.trim().is_empty() { String::new() } else { format!("{indent}{m}") });
        }
    }
    let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let t = rest[n.len()..].strip_prefix(". ")?;
    let k: u32 = n.parse().ok()?;
    Some(if t.trim().is_empty() { String::new() } else { format!("{indent}{}. ", k.saturating_add(1)) })
}

/// Ctrl+Enter: thường → việc cần làm → xong → việc cần làm.
pub fn toggle_todo(line: &str) -> String {
    let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let rest = &line[indent.len()..];
    if let Some(t) = rest.strip_prefix("- [ ] ") {
        format!("{indent}- [x] {t}")
    } else if let Some(t) = rest.strip_prefix("- [x] ") {
        format!("{indent}- [ ] {t}")
    } else {
        format!("{indent}- [ ] {}", rest.strip_prefix("- ").unwrap_or(rest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let d = std::env::temp_dir().join(format!("vut-notes-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        assert_eq!(title_of("\n# Họp tuần\nabc"), "Họp tuần");
        assert_eq!(title_of("- [ ] mua sữa"), "mua sữa");
        assert_eq!(new_path(&d, "# a/b: c?").file_name().unwrap(), "a b c.md");
        assert_eq!(new_path(&d, "con").file_name().unwrap(), "Note con.md");
        let Saved::Ok(p, t) = save(&d, None, 0, "# Họp\nx").unwrap() else { panic!() };
        assert_eq!(new_path(&d, "Họp").file_name().unwrap(), "Họp (2).md");
        assert!(matches!(save(&d, Some(&p), t, "# Họp\ny").unwrap(), Saved::Ok(..)));
        // sửa từ bên ngoài → không ghi đè
        assert!(matches!(save(&d, Some(&p), t - 5000, "# Họp\nz").unwrap(), Saved::Conflict(..)));
        assert_eq!(read(&p).unwrap(), "# Họp\ny");
        assert_eq!(list(&d).len(), 2);
        // giữ CRLF
        fs::write(&p, "a\r\nb").unwrap();
        save(&d, Some(&p), mtime(&p), "a\nb\nc").unwrap();
        assert_eq!(read(&p).unwrap(), "a\r\nb\r\nc");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn lists() {
        assert_eq!(continue_list("  - việc"), Some("  - ".into()));
        assert_eq!(continue_list("- [x] xong"), Some("- [ ] ".into()));
        assert_eq!(continue_list("9. chín"), Some("10. ".into()));
        assert_eq!(continue_list("- "), Some("".into()));
        assert_eq!(continue_list("thường"), None);
        assert_eq!(toggle_todo("mua"), "- [ ] mua");
        assert_eq!(toggle_todo(&toggle_todo("- mua")), "- [x] mua");
    }
}
