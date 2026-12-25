//! Tìm mờ, bỏ dấu tiếng Việt: "may tinh" khớp "Máy tính", "vsc" khớp "Visual Studio Code".

pub fn fold_char(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'à'|'á'|'ả'|'ã'|'ạ'|'ă'|'ằ'|'ắ'|'ẳ'|'ẵ'|'ặ'|'â'|'ầ'|'ấ'|'ẩ'|'ẫ'|'ậ'|'ä'|'å' => 'a',
        'è'|'é'|'ẻ'|'ẽ'|'ẹ'|'ê'|'ề'|'ế'|'ể'|'ễ'|'ệ'|'ë' => 'e',
        'ì'|'í'|'ỉ'|'ĩ'|'ị'|'ï'|'î' => 'i',
        'ò'|'ó'|'ỏ'|'õ'|'ọ'|'ô'|'ồ'|'ố'|'ổ'|'ỗ'|'ộ'|'ơ'|'ờ'|'ớ'|'ở'|'ỡ'|'ợ'|'ö' => 'o',
        'ù'|'ú'|'ủ'|'ũ'|'ụ'|'ư'|'ừ'|'ứ'|'ử'|'ữ'|'ự'|'ü'|'û' => 'u',
        'ỳ'|'ý'|'ỷ'|'ỹ'|'ỵ' => 'y',
        'đ' => 'd',
        c => c,
    }
}

pub fn fold(s: &str) -> String {
    // U+0300..036F: dấu tổ hợp (tiếng Việt dạng NFD)
    s.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(fold_char).collect()
}

/// Điểm khớp giữa query và text (cả hai đã `fold`). None = không khớp.
/// Mỗi từ trong query phải khớp.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q = query.trim();
    if q.is_empty() {
        return Some(0);
    }
    if text == q {
        return Some(1000);
    }
    if text.starts_with(q) {
        return Some(900 - (text.len() as i32 - q.len() as i32).min(100));
    }
    let mut total = 0;
    let mut n = 0;
    for tok in q.split_whitespace() {
        total += token(tok, text)?;
        n += 1;
    }
    Some(total / n)
}

fn token(tok: &str, text: &str) -> Option<i32> {
    // Mọi kiểu khớp bên dưới đều cần các chữ của tok xuất hiện theo thứ tự trong text:
    // loại nhanh phần lớn mục không khớp bằng một vòng quét byte trước khi chấm điểm.
    if !in_order(tok.as_bytes(), text.as_bytes()) {
        return None;
    }
    if let Some(i) = find_word_start(tok, text) {
        return Some(700 - (i as i32).min(100));
    }
    if tok.chars().count() >= 2 && initials_contain(tok, text) {
        return Some(600);
    }
    if let Some(i) = text.find(tok) {
        return Some(400 - (i as i32).min(100));
    }
    subsequence(tok, text)
}

fn in_order(tok: &[u8], text: &[u8]) -> bool {
    let mut i = 0;
    for &b in text {
        if i == tok.len() {
            break;
        }
        if b == tok[i] {
            i += 1;
        }
    }
    i == tok.len()
}

fn find_word_start(tok: &str, text: &str) -> Option<usize> {
    let mut prev_alnum = false;
    for (i, c) in text.char_indices() {
        if !prev_alnum && text[i..].starts_with(tok) {
            return Some(i);
        }
        prev_alnum = c.is_alphanumeric();
    }
    None
}

/// Chữ đầu các từ của `text` có chứa `tok` liền nhau không ("vsc" ↔ "visual studio code").
/// Chạy cho mọi mục ở mỗi phím gõ, nên dùng mảng trên stack thay vì tạo chuỗi.
fn initials_contain(tok: &str, text: &str) -> bool {
    let mut buf = ['\0'; 64];
    let mut n = 0;
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        if let Some(c) = w.chars().next() {
            if n == buf.len() {
                break;
            }
            buf[n] = c;
            n += 1;
        }
    }
    let m = tok.chars().count();
    m <= n && (0..=n - m).any(|s| tok.chars().zip(&buf[s..]).all(|(a, b)| a == *b))
}

/// Khớp dãy con; phạt khoảng hở để "cr" không kéo theo mọi thứ có c…r.
fn subsequence(tok: &str, text: &str) -> Option<i32> {
    if tok.chars().count() < 3 {
        return None;
    }
    let mut it = tok.chars().peekable();
    let (mut gaps, mut started) = (0, false);
    for c in text.chars() {
        match it.peek() {
            None => break,
            Some(&t) if t == c => {
                it.next();
                started = true;
            }
            _ if started => gaps += 1,
            _ => {}
        }
    }
    (it.peek().is_none() && gaps <= tok.chars().count() * 3).then_some(250 - gaps as i32 * 8)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(q: &str, t: &str) -> Option<i32> {
        score(&fold(q), &fold(t))
    }
    #[test]
    fn vietnamese() {
        assert!(s("may tinh", "Máy tính").is_some());
        assert!(s("ghi chu", "Ghi chú").is_some());
        assert!(s("dong bo", "Đồng bộ").is_some());
        assert_eq!(fold("tie\u{302}\u{301}ng"), "tieng");
    }
    #[test]
    fn ranking() {
        assert!(s("vsc", "Visual Studio Code") > s("vsc", "Vivaldi Super Clean x"). map(|x| x - 1));
        assert!(s("code", "Code") > s("code", "Visual Studio Code"));
        assert!(s("code", "Visual Studio Code") > s("code", "Barcode"));
        assert!(s("xyz", "Notepad").is_none());
        assert!(s("ntpd", "Notepad").is_some());
    }
}
