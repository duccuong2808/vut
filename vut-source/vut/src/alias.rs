//! Alias: tên gõ tắt người dùng đặt cho một kết quả. Mỗi kết quả một alias, mỗi alias một kết quả.
//! `aliases.tsv`: mỗi dòng `alias⇥khoá⇥tiêu đề`.
use crate::{config::write_atomic, search::fold};
use std::{fs, path::PathBuf};

/// Độ dài tối đa (đơn vị UTF-16, như giới hạn của ô nhập).
pub const MAX: usize = 24;

#[derive(Clone, Debug, PartialEq)]
pub struct Alias {
    pub alias: String,
    /// `Item.key` của kết quả.
    pub key: String,
    /// Tên lúc gán, để hiện trong Cài đặt khi không có sẵn kết quả.
    pub title: String,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// Kết quả khác (tiêu đề) đang dùng alias này.
    Taken(String),
    Write,
}

pub struct Aliases {
    path: PathBuf,
    list: Vec<Alias>,
}

/// Gọn khoảng trắng; tab và xuống dòng cũng thành dấu cách nên không làm hỏng file.
fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Aliases {
    pub fn load(path: PathBuf) -> Aliases {
        let mut a = Aliases { path, list: vec![] };
        for l in fs::read_to_string(&a.path).unwrap_or_default().lines() {
            let mut p = l.splitn(3, '\t');
            let (Some(alias), Some(key)) = (p.next(), p.next()) else { continue };
            // File sửa tay: dòng trùng thì giữ dòng đầu
            if !clean(alias).is_empty() && !key.is_empty() && a.get(key).is_none() && a.owner(alias).is_none() {
                a.list.push(Alias { alias: clean(alias), key: key.into(), title: clean(p.next().unwrap_or("")) });
            }
        }
        a.sort();
        a
    }
    fn sort(&mut self) {
        self.list.sort_by_cached_key(|a| fold(&a.alias));
    }
    /// Theo thứ tự alias.
    pub fn list(&self) -> &[Alias] {
        &self.list
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.list.iter().find(|a| a.key == key).map(|a| a.alias.as_str())
    }
    /// Kết quả đang dùng alias này, không phân biệt hoa thường và dấu.
    pub fn owner(&self, alias: &str) -> Option<&Alias> {
        let f = fold(&clean(alias));
        self.list.iter().find(|a| fold(&a.alias) == f)
    }
    /// Đặt, thay, hoặc xoá (alias trống). Lỗi thì giữ nguyên như cũ.
    pub fn set(&mut self, key: &str, title: &str, alias: &str) -> Result<(), Error> {
        let alias = clean(alias);
        if let Some(o) = self.owner(&alias).filter(|o| o.key != key) {
            return Err(Error::Taken(o.title.clone()));
        }
        let old = self.list.clone();
        self.list.retain(|a| a.key != key);
        if !alias.is_empty() {
            self.list.push(Alias { alias, key: key.into(), title: clean(title) });
            self.sort();
        }
        let s: String = self.list.iter().map(|a| format!("{}\t{}\t{}\n", a.alias, a.key, a.title)).collect();
        write_atomic(&self.path, s.as_bytes()).map_err(|_| {
            self.list = old;
            Error::Write
        })
    }
    /// Các alias bắt đầu bằng từ khoá (đã `fold`); true = trùng hẳn.
    pub fn hits<'a>(&'a self, folded: &str) -> impl Iterator<Item = (&'a Alias, bool)> + 'a {
        let q = clean(folded);
        self.list.iter().filter_map(move |a| {
            let f = fold(&a.alias);
            (!q.is_empty() && f.starts_with(&q)).then(|| (a, f == q))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("vut-alias-{name}-{}.tsv", std::process::id()));
        let _ = fs::remove_file(&p);
        p
    }

    #[test]
    fn set_replace_remove_and_reload() {
        let p = file("set");
        let mut a = Aliases::load(p.clone());
        assert_eq!(a.set("app:chrome", "Google Chrome", "  gc "), Ok(()));
        assert_eq!(a.set("sys:lock", "Lock\tPC", "khoá  máy"), Ok(()));
        assert_eq!(a.get("app:chrome"), Some("gc"));
        // Mỗi kết quả một alias: đặt lại là thay
        assert_eq!(a.set("app:chrome", "Google Chrome", "web"), Ok(()));
        let b = Aliases::load(p.clone());
        assert_eq!(b.get("app:chrome"), Some("web"));
        assert_eq!(b.get("sys:lock"), Some("khoá máy"));
        assert_eq!(b.list().iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Lock PC", "Google Chrome"]);
        // Để trống là xoá
        assert_eq!(a.set("app:chrome", "Google Chrome", "  "), Ok(()));
        assert_eq!(Aliases::load(p.clone()).get("app:chrome"), None);
        let _ = fs::remove_file(p);
    }
    #[test]
    fn duplicate_is_refused_ignoring_case_and_accents() {
        let p = file("dup");
        let mut a = Aliases::load(p.clone());
        a.set("app:a", "A", "Nhạc").unwrap();
        assert_eq!(a.set("app:b", "B", "nhac"), Err(Error::Taken("A".into())));
        assert_eq!(a.get("app:b"), None);
        assert_eq!(a.get("app:a"), Some("Nhạc"));
        // Sửa hoa thường của chính nó thì được
        assert_eq!(a.set("app:a", "A", "NHẠC"), Ok(()));
        let _ = fs::remove_file(p);
    }
    #[test]
    fn matching() {
        let p = file("match");
        let mut a = Aliases::load(p.clone());
        a.set("app:a", "A", "Đọc").unwrap();
        a.set("app:b", "B", "docs").unwrap();
        let hits = |q: &str| a.hits(&fold(q)).map(|(x, exact)| (x.key.as_str(), exact)).collect::<Vec<_>>();
        assert_eq!(hits("DOC"), [("app:a", true), ("app:b", false)]);
        assert_eq!(hits(" docs "), [("app:b", true)]);
        assert_eq!(hits("docs x"), []);
        assert_eq!(hits("oc"), []);
        assert_eq!(hits("  "), []);
        let _ = fs::remove_file(p);
    }
    #[test]
    fn broken_or_duplicate_lines_are_skipped() {
        let p = file("broken");
        fs::write(&p, "rác\ngc\tapp:chrome\tChrome\n\tapp:x\tX\nGC\tapp:other\tOther\nz\tapp:chrome\tChrome\nn\tnote:C:\\a b.md\r\n").unwrap();
        let a = Aliases::load(p.clone());
        assert_eq!(a.list().iter().map(|x| (x.alias.as_str(), x.key.as_str(), x.title.as_str())).collect::<Vec<_>>(), [("gc", "app:chrome", "Chrome"), ("n", "note:C:\\a b.md", "")]);
        let _ = fs::remove_file(p);
    }
    #[test]
    fn failed_write_keeps_the_old_list() {
        // Đường dẫn là thư mục nên không ghi được
        let p = file("dir");
        fs::create_dir_all(&p).unwrap();
        let mut a = Aliases::load(p.clone());
        assert_eq!(a.set("app:a", "A", "a"), Err(Error::Write));
        assert_eq!(a.get("app:a"), None);
        let _ = fs::remove_dir_all(p);
    }
}
