//! Đa ngôn ngữ. Chuỗi tiếng Anh nằm ngay trong code và là khoá tra bản dịch.
//!
//! Thêm ngôn ngữ: tạo `lang/xx.txt` (chép từ `vi.txt`), thêm một dòng vào `LANGS`.
//! `cargo test --lib` báo chuỗi nào chưa dịch.
use std::{collections::HashMap, fmt::Display, sync::{atomic::{AtomicUsize, Ordering}, OnceLock}};

/// (mã, tên hiển thị, nội dung file dịch). Phần tử đầu là mặc định.
pub static LANGS: &[(&str, &str, &str)] = &[
    ("en", "English", ""),
    ("vi", "Tiếng Việt", include_str!("../lang/vi.txt")),
];

type Map = HashMap<&'static str, &'static str>;
static CUR: AtomicUsize = AtomicUsize::new(0);

fn maps() -> &'static [Map] {
    static M: OnceLock<Vec<Map>> = OnceLock::new();
    M.get_or_init(|| LANGS.iter().map(|l| parse(l.2)).collect())
}
fn parse(s: &'static str) -> Map {
    s.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" => ")).map(|(k, v)| (k, v.trim_end())).collect()
}

pub fn set(code: &str) {
    CUR.store(LANGS.iter().position(|l| l.0 == code).unwrap_or(0), Ordering::Relaxed);
}
pub fn code() -> &'static str {
    LANGS[CUR.load(Ordering::Relaxed)].0
}
/// Bản dịch, hoặc chính chuỗi tiếng Anh nếu chưa có.
pub fn tr(en: &'static str) -> &'static str {
    maps()[CUR.load(Ordering::Relaxed)].get(en).copied().unwrap_or(en)
}
/// Đánh dấu chuỗi trong dữ liệu tĩnh cần dịch; `tr` được gọi lúc hiển thị.
pub const fn mark(en: &'static str) -> &'static str {
    en
}
/// Như `tr`, điền lần lượt vào từng `{}`.
pub fn tf(en: &'static str, args: &[&dyn Display]) -> String {
    let mut parts = tr(en).split("{}");
    let mut out = parts.next().unwrap_or("").to_string();
    let mut args = args.iter();
    for p in parts {
        if let Some(a) = args.next() {
            out += &a.to_string();
        }
        out += p;
    }
    out
}
pub fn tn(n: usize, one: &'static str, many: &'static str) -> String {
    tf(if n == 1 { one } else { many }, &[&n])
}
/// Tên ở mọi ngôn ngữ, để gõ "tat may" vẫn ra "Shut down" khi đang dùng tiếng Anh.
pub fn every(en: &'static str) -> impl Iterator<Item = &'static str> {
    std::iter::once(en).chain(maps().iter().filter_map(move |m| m.get(en).copied()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Mọi chuỗi truyền vào tr/tf/tn trong src/.
    fn used() -> BTreeSet<String> {
        fn walk(d: &std::path::Path, out: &mut BTreeSet<String>) {
            for f in std::fs::read_dir(d).unwrap().flatten() {
                let p = f.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|e| e == "rs") && !p.ends_with("i18n.rs") {
                    let s = std::fs::read_to_string(&p).unwrap();
                    for open in ["tr(\"", "tf(\"", "every(\"", "both(\"", "mark(\"", "tn("] {
                        for (i, _) in s.match_indices(open) {
                            let r = &s[i + open.len()..];
                            if open == "tn(" {
                                let r = &r[..r.find('\n').unwrap()];
                                out.extend(r.split('"').skip(1).step_by(2).filter(|x| x.starts_with("{}")).map(String::from));
                            } else {
                                out.insert(r[..r.find('"').unwrap()].to_string());
                            }
                        }
                    }
                }
            }
        }
        let mut out = BTreeSet::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        out
    }
    #[test]
    fn complete() {
        let used = used();
        assert!(used.len() > 80, "{}", used.len());
        for (code, _, src) in &LANGS[1..] {
            let m = parse(src);
            let missing: Vec<_> = used.iter().filter(|k| !m.contains_key(k.as_str())).collect();
            assert!(missing.is_empty(), "{code} thiếu: {missing:#?}");
            for (k, v) in &m {
                assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "{code}: số chỗ điền khác nhau ở {k}");
            }
        }
    }
    #[test]
    fn fill() {
        assert_eq!(tf("Image {} × {}", &[&3, &4]), "Image 3 × 4");
        assert_eq!(tn(1, "{} item", "{} items"), "1 item");
        assert!(every("Shut down").any(|s| s == "Tắt máy"));
    }
}
