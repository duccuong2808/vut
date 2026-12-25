//! Emoji và ký tự đặc biệt, tìm bằng tiếng Anh hoặc tiếng Việt (có dấu hay không đều được).
use crate::search::{fold, score};
use std::sync::OnceLock;

pub struct Emoji {
    pub ch: &'static str,
    pub en: &'static str,
    pub vi: &'static str,
    /// Mọi từ khoá đã `fold`, để chấm điểm nhanh.
    keys: String,
}
impl Emoji {
    /// Tên ngắn theo ngôn ngữ, viết hoa chữ đầu.
    pub fn name(&self, vi: bool) -> String {
        let n = if vi { self.vi } else { self.en };
        let n = n.split(',').next().unwrap_or(n).trim();
        let mut c = n.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

pub fn all() -> &'static [Emoji] {
    static E: OnceLock<Vec<Emoji>> = OnceLock::new();
    E.get_or_init(|| {
        include_str!("../lang/emoji.txt").lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).filter_map(|l| {
            let mut p = l.splitn(3, '|');
            let (ch, en, vi) = (p.next()?, p.next()?, p.next()?);
            Some(Emoji { ch, en, vi, keys: fold(&format!("{en}, {vi}")) })
        }).collect()
    })
}

/// Kết quả tốt nhất trước. Query rỗng trả về danh sách mặc định.
pub fn search(q: &str, max: usize) -> Vec<&'static Emoji> {
    let q = fold(q.trim());
    let all = all();
    if q.is_empty() {
        return all.iter().take(max).collect();
    }
    let mut v: Vec<(i32, usize)> = all.iter().enumerate().filter_map(|(i, e)| {
        // Chấm điểm theo từng cụm từ khoá, lấy cụm khớp nhất
        let best = e.keys.split(',').filter_map(|k| score(&q, k.trim())).max()?;
        Some((best, i))
    }).collect();
    v.sort_by_key(|(s, i)| (-*s, *i));
    v.into_iter().take(max).map(|(_, i)| &all[i]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_and_search() {
        assert!(all().len() > 400);
        assert!(all().iter().all(|e| !e.ch.is_empty() && !e.en.is_empty() && !e.vi.is_empty()));
        assert_eq!(search("cười", 1)[0].ch, "😀");
        assert_eq!(search("cuoi ra nuoc mat", 1)[0].ch, "😂");
        assert_eq!(search("heart", 1)[0].ch, "❤️");
        assert_eq!(search("tim vo", 1)[0].ch, "💔");
        assert_eq!(search("dong", 3).iter().filter(|e| e.ch == "₫").count(), 1);
        assert_eq!(search("li xi", 1)[0].ch, "🧧");
        assert!(search("zzqqxx", 5).is_empty());
        assert_eq!(search("👍", 1).len(), 0);
        assert_eq!(all()[0].name(true), "Mặt cười");
        assert_eq!(all()[0].name(false), "Grinning face");
    }
}
