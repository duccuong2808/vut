//! Xử lý text đang bôi đen ở ứng dụng khác (phần đọc nằm ở `win/select.rs`).

/// Dài hơn mức này thì bỏ qua hẳn, không cắt bớt.
pub const MAX: usize = 50_000;

/// Bỏ ký tự rác của trình đọc màn hình, thống nhất xuống dòng. None nếu trống hoặc quá dài.
pub fn clean(s: &str) -> Option<String> {
    let s = s.replace("\r\n", "\n").replace(['\r', '\u{0B}', '\u{2028}', '\u{2029}'], "\n").replace(['\0', '\u{FFFC}', '\u{FEFF}'], "");
    let s = s.trim();
    (!s.is_empty() && s.chars().count() <= MAX).then(|| s.to_string())
}

/// Một dòng ngắn để hiện trong danh sách.
pub fn snippet(s: &str, max: usize) -> String {
    let mut it = s.split_whitespace();
    let mut out = String::new();
    // Chỉ đọc vừa đủ, text có thể rất dài
    for p in it.by_ref() {
        if !out.is_empty() { out.push(' '); }
        out += p;
        if out.chars().count() > max {
            return out.chars().take(max).collect::<String>().trim_end().to_string() + "…";
        }
    }
    out
}

/// Có chữ cái chỉ tiếng Việt mới dùng (đ, ơ, ư và các chữ mang dấu hỏi, ngã, nặng, dấu kép).
/// Không tính à, é, ê, ô… vì tiếng Pháp, Bồ Đào Nha cũng có.
pub fn is_vietnamese(s: &str) -> bool {
    s.chars().any(|c| matches!(c, 'đ' | 'Đ' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | '\u{1EA0}'..='\u{1EF9}' | '\u{0309}' | '\u{0323}'))
}

/// Đáng thử tính: một dòng ngắn, không phải ngày tháng, số điện thoại hay mã số (`2026-12-24`, `24/7`).
pub fn maybe_math(s: &str) -> bool {
    s.chars().count() <= 200 && !s.contains('\n') && !s.chars().all(|c| c.is_ascii_digit() || "-/. ".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning() {
        assert_eq!(clean("  a\r\nb\rc\u{FFFC}\0 ").as_deref(), Some("a\nb\nc"));
        assert_eq!(clean(" \r\n\u{FFFC}"), None);
        assert!(clean(&"ư".repeat(MAX)).is_some());
        assert_eq!(clean(&"a".repeat(MAX + 1)), None);
    }
    #[test]
    fn snippets() {
        assert_eq!(snippet("một\n  hai\tba", 60), "một hai ba");
        assert_eq!(snippet("một hai ba", 7), "một hai…");
        assert_eq!(snippet(&"x".repeat(500), 5), "xxxxx…");
    }
    #[test]
    fn vietnamese() {
        for s in ["Tiếng Việt", "đi", "THƯ VIỆN", "tie\u{0302}\u{0301}ng Vie\u{0323}\u{0302}t"] {
            assert!(is_vietnamese(s), "{s}");
        }
        for s in ["The quick brown fox", "déjà vu, forêt, hôtel", "São Paulo", "日本語", "Привет", ""] {
            assert!(!is_vietnamese(s), "{s}");
        }
    }
    #[test]
    fn math() {
        use crate::{calc::*, rates::Rates};
        let r = Rates::default();
        let c = Ctx { rates: &r, comma_decimal: false };
        let answered = |s: &str| maybe_math(s) && matches!(eval(s, &c), Outcome::Answer(_));
        for s in ["(120+80)*3", "10 km", "5ft 11in to cm", "15% of 80"] {
            assert!(answered(s), "{s}");
        }
        for s in ["hello", "123", "The 3 pigs", "v1.2", "0987 654 321", "0987-654-321", "2026-12-24", "24/12/2026", "24/7", "a - b", "1+2\n3+4"] {
            assert!(!answered(s), "{s}");
        }
    }
}
