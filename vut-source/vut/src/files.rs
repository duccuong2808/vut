//! Chỉ mục tên file trong vài thư mục người dùng: quét ở thread phụ, tìm ngay trên RAM.
use crate::search::{fold, score};
use std::path::{Path, PathBuf};

/// Một file hay thư mục trong chỉ mục. Gọn để giữ cả trăm nghìn mục:
/// đường dẫn lưu một lần, tên là phần cuối của nó; chỉ thêm một chuỗi tên đã `fold` để tìm.
#[derive(Clone, Debug)]
pub struct Entry {
    path: Box<str>,
    folded: Box<str>,
    pub size: u64,
    /// Giây Unix lần sửa cuối.
    pub mtime: i64,
    /// Vị trí (byte) bắt đầu tên trong `path`.
    name_at: u32,
    pub dir: bool,
    /// Có trong danh sách file mở gần đây của Windows.
    pub recent: bool,
}
impl Entry {
    /// None nếu đường dẫn không đổi được sang Unicode hợp lệ (tên file hỏng: không mở được đúng).
    pub fn new(path: PathBuf, dir: bool, size: u64, mtime: i64) -> Option<Entry> {
        let path: Box<str> = path.into_os_string().into_string().ok()?.into_boxed_str();
        let name_at = path.rfind(['\\', '/']).map_or(0, |i| i + 1);
        let folded = fold(&path[name_at..]).into_boxed_str();
        Some(Entry { path, folded, size, mtime, name_at: name_at as u32, dir, recent: false })
    }
    pub fn path(&self) -> &Path {
        Path::new(&*self.path)
    }
    pub fn path_str(&self) -> &str {
        &self.path
    }
    pub fn name(&self) -> &str {
        &self.path[self.name_at as usize..]
    }
    pub(crate) fn folded(&self) -> &str {
        &self.folded
    }
}

/// Thư mục bỏ qua: nặng, sinh tự động, hoặc của hệ thống.
const SKIP: &[&str] = &["node_modules", "__pycache__", ".git", ".svn", ".hg", ".venv", "venv", "$recycle.bin", "system volume information", ".cache", ".gradle", ".idea", ".vs"];

pub struct Limits {
    pub max_entries: usize,
    pub max_depth: u32,
}
pub const DEFAULT: Limits = Limits { max_entries: 150_000, max_depth: 7 };

pub fn scan(roots: &[PathBuf], lim: &Limits) -> Vec<Entry> {
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    for r in roots {
        let key = fold(&r.to_string_lossy());
        if seen.insert(key) {
            walk(r, 0, lim, &mut out);
        }
    }
    out.shrink_to_fit();
    out
}

pub fn mtime(m: &std::fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(windows)]
fn hidden(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x6 != 0 // HIDDEN | SYSTEM
}
#[cfg(not(windows))]
fn hidden(_: &std::fs::Metadata) -> bool {
    false
}

fn walk(d: &Path, depth: u32, lim: &Limits, out: &mut Vec<Entry>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    for f in rd.flatten() {
        if out.len() >= lim.max_entries {
            return;
        }
        // Trên Windows, thông tin này có sẵn từ lần liệt kê thư mục: không tốn thêm lời gọi hệ thống,
        // và không đi theo liên kết (như symlink_metadata).
        let Ok(m) = f.metadata() else { continue };
        // Liên kết và junction (như "My Music") dễ tạo vòng lặp
        if m.file_type().is_symlink() || hidden(&m) {
            continue;
        }
        let dir = m.is_dir();
        let name = f.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') && dir || name.starts_with("~$") || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") {
            continue;
        }
        if dir && SKIP.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            continue;
        }
        let path = f.path();
        if dir && depth < lim.max_depth {
            let Some(e) = Entry::new(path, true, 0, mtime(&m)) else { continue };
            walk(Path::new(e.path_str()), depth + 1, lim, out);
            out.push(e);
        } else if let Some(e) = Entry::new(path, dir, if dir { 0 } else { m.len() }, mtime(&m)) {
            out.push(e);
        }
    }
}

/// Đường dẫn để so sánh: viết thường, một kiểu dấu gạch.
fn norm(s: &str) -> String {
    s.to_lowercase().replace('/', "\\")
}

/// Đánh dấu file mở gần đây; file gần đây chưa nằm trong chỉ mục thì thêm vào.
/// Chỉ dựng bảng cho vài trăm file gần đây, không cho cả chỉ mục.
pub fn mark_recent(v: &mut Vec<Entry>, recent: &[PathBuf]) {
    use std::collections::HashMap;
    // Tên đã fold → các đường dẫn gần đây (viết thường) có tên đó
    let mut want: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for p in recent {
        let Some(s) = p.to_str() else { continue };
        let name = s.rsplit(['\\', '/']).next().unwrap_or(s);
        want.entry(fold(name)).or_default().push((norm(s), false));
    }
    for e in v.iter_mut() {
        if let Some(list) = want.get_mut(&*e.folded) {
            let lower = norm(&e.path);
            if let Some(hit) = list.iter_mut().find(|(p, _)| *p == lower) {
                hit.1 = true;
                e.recent = true;
            }
        }
    }
    let found: std::collections::HashSet<&str> = want.values().flatten().filter(|(_, f)| *f).map(|(p, _)| p.as_str()).collect();
    for p in recent {
        if p.to_str().is_some_and(|s| found.contains(norm(s).as_str())) {
            continue;
        }
        let Ok(m) = std::fs::metadata(p) else { continue };
        if let Some(mut e) = Entry::new(p.clone(), m.is_dir(), if m.is_dir() { 0 } else { m.len() }, mtime(&m)) {
            e.recent = true;
            v.push(e);
        }
    }
}

/// Điểm cộng cho file mới sửa; `age`: giây.
pub(crate) fn freshness(age: i64) -> i32 {
    if age < 7 * 86400 { 30 } else if age < 60 * 86400 { 12 } else { 0 }
}

/// (điểm, chỉ số) tốt nhất trước. `q` đã `fold`.
pub fn search(v: &[Entry], q: &str, max: usize, now: i64) -> Vec<(i32, usize)> {
    let q = q.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut r: Vec<(i32, usize)> = v.iter().enumerate().filter_map(|(i, e)| {
        let mut s = score(q, &e.folded)?;
        if e.recent { s += 60; }
        s += freshness(now - e.mtime);
        if e.dir { s -= 5; }
        Some((s, i))
    }).collect();
    top(&mut r, max, |&(s, i)| (-s, v[i].path.len() - v[i].name_at as usize));
    r
}

/// Giữ `max` phần tử nhỏ nhất theo `key`, đã sắp xếp. Không sắp cả danh sách khi chỉ cần vài chục.
fn top<T, K: Ord>(r: &mut Vec<T>, max: usize, key: impl Fn(&T) -> K) {
    if r.len() > max && max > 0 {
        r.select_nth_unstable_by_key(max - 1, &key);
        r.truncate(max);
    }
    r.sort_by_key(key);
    r.truncate(max);
}

/// Gần đây nhất trước: file mở gần đây, rồi file mới sửa.
pub fn latest(v: &[Entry], max: usize) -> Vec<usize> {
    let mut r: Vec<usize> = (0..v.len()).filter(|i| !v[*i].dir).collect();
    top(&mut r, max, |&i| (!v[i].recent, -v[i].mtime));
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_and_find() {
        let root = std::env::temp_dir().join(format!("vut-files-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Báo cáo/2026")).unwrap();
        std::fs::create_dir_all(root.join("node_modules/x")).unwrap();
        std::fs::write(root.join("Báo cáo/2026/Doanh thu quý 4.xlsx"), b"x").unwrap();
        std::fs::write(root.join("Báo cáo/ghi chu.txt"), b"hello").unwrap();
        std::fs::write(root.join("node_modules/x/doanh.js"), b"").unwrap();
        std::fs::write(root.join("Desktop.ini"), b"").unwrap();
        let v = scan(&[root.clone()], &DEFAULT);
        assert!(v.iter().all(|e| !e.path_str().to_lowercase().contains("node_modules")));
        assert!(v.iter().all(|e| e.name() != "Desktop.ini"));
        let hit = search(&v, &fold("doanh thu"), 5, 0);
        assert_eq!(v[hit[0].1].name(), "Doanh thu quý 4.xlsx");
        assert_eq!(v[hit[0].1].size, 1);
        assert!(v[hit[0].1].path().ends_with("Báo cáo/2026/Doanh thu quý 4.xlsx"));
        assert_eq!(v[search(&v, "bao cao", 5, 0)[0].1].name(), "Báo cáo");
        assert!(v.iter().find(|e| e.name() == "Báo cáo").unwrap().dir);
        assert!(search(&v, "zzqq", 5, 0).is_empty());
        let l = latest(&v, 10);
        assert_eq!(l.len(), 2);
        assert_eq!(latest(&v, 1).len(), 1);
        let mut v2 = v.clone();
        let n = v2.len();
        // Khác hoa thường vẫn nhận ra là cùng file; file ngoài chỉ mục thì được thêm
        let outside = std::env::temp_dir().join(format!("vut-recent-{}.txt", std::process::id()));
        std::fs::write(&outside, b"r").unwrap();
        let upper = PathBuf::from(root.join("Báo cáo/GHI CHU.txt"));
        mark_recent(&mut v2, &[upper, outside.clone()]);
        assert!(v2.iter().any(|e| e.recent && e.name() == "ghi chu.txt"));
        assert_eq!(v2.len(), n + 1);
        assert!(v2.last().unwrap().recent);
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn top_keeps_order() {
        let mut v: Vec<i32> = (0..100).rev().collect();
        top(&mut v, 5, |x| *x);
        assert_eq!(v, [0, 1, 2, 3, 4]);
        let mut w = vec![3, 1, 2];
        top(&mut w, 10, |x| *x);
        assert_eq!(w, [1, 2, 3]);
    }
}
