//! Hỏi Arke (trình quản lý file) để tìm trên toàn máy bằng chỉ mục có sẵn của nó.
//! Phần này chỉ lo nội dung gói tin; `win/arke.rs` lo đường truyền.
//! Định dạng JSON: `docs/integration.md` của Arke, phiên bản 1.

#[derive(Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub dir: bool,
    pub size: u64,
}

/// Chuỗi JSON, kể cả hai dấu nháy.
pub fn quote(t: &str) -> String {
    let mut s = String::from('"');
    for c in t.chars() {
        match c {
            '"' | '\\' => s.extend(['\\', c]),
            c if c < ' ' => s += &format!("\\u{:04x}", c as u32),
            c => s.push(c),
        }
    }
    s + "\""
}

/// Gói tin gửi qua pipe: các trường UTF-16, mỗi trường kết thúc bằng NUL.
pub fn request(q: &str, limit: usize) -> Vec<u8> {
    let s = format!("api\0{{\"v\":1,\"cmd\":\"search\",\"query\":{},\"limit\":{limit}}}\0", quote(q));
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// None nếu Arke báo lỗi (chưa lập xong chỉ mục, cú pháp sai…) hoặc trả lời không đọc được.
pub fn parse(s: &str) -> Option<Vec<Hit>> {
    let mut p = Json { s, at: 0 };
    let v = p.value(0)?;
    p.space();
    let Value::List(hits) = (p.at == s.len()).then_some(v)?.take("hits")? else { return None };
    hits.into_iter().map(|mut h| {
        let Value::Text(path) = h.take("path")? else { return None };
        let dir = matches!(h.take("is_dir"), Some(Value::Bool(true)));
        let size = if let Some(Value::Num(n)) = h.take("size") { n as u64 } else { 0 };
        Some(Hit { path, dir, size })
    }).collect()
}

enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Text(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}
impl Value {
    fn take(&mut self, key: &str) -> Option<Value> {
        let Value::Map(m) = self else { return None };
        let i = m.iter().position(|(k, _)| k == key)?;
        Some(m.swap_remove(i).1)
    }
}

/// Bộ đọc JSON nhỏ, đủ cho câu trả lời của Arke; không cần kéo cả serde vào.
struct Json<'a> {
    s: &'a str,
    at: usize,
}
impl Json<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.at).copied()
    }
    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.at += 1;
        }
    }
    /// Bỏ khoảng trắng rồi ăn `t` nếu gặp.
    fn eat(&mut self, t: &str) -> bool {
        self.space();
        let hit = self.s.as_bytes()[self.at..].starts_with(t.as_bytes());
        if hit { self.at += t.len(); }
        hit
    }
    fn value(&mut self, depth: u32) -> Option<Value> {
        if depth > 16 {
            return None;
        }
        if self.eat("null") { return Some(Value::Null); }
        if self.eat("true") { return Some(Value::Bool(true)); }
        if self.eat("false") { return Some(Value::Bool(false)); }
        if self.eat("[") {
            let mut v = vec![];
            if self.eat("]") { return Some(Value::List(v)); }
            loop {
                v.push(self.value(depth + 1)?);
                if self.eat("]") { return Some(Value::List(v)); }
                if !self.eat(",") { return None; }
            }
        }
        if self.eat("{") {
            let mut v = vec![];
            if self.eat("}") { return Some(Value::Map(v)); }
            loop {
                let k = self.text()?;
                if !self.eat(":") { return None; }
                v.push((k, self.value(depth + 1)?));
                if self.eat("}") { return Some(Value::Map(v)); }
                if !self.eat(",") { return None; }
            }
        }
        if self.peek()? == b'"' {
            return self.text().map(Value::Text);
        }
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
            self.at += 1;
        }
        self.s[from..self.at].parse().ok().map(Value::Num)
    }
    fn hex(&mut self) -> Option<u16> {
        let h = self.s.get(self.at..self.at + 4)?;
        self.at += 4;
        u16::from_str_radix(h, 16).ok()
    }
    fn text(&mut self) -> Option<String> {
        if !self.eat("\"") {
            return None;
        }
        let mut out = String::new();
        loop {
            let c = self.s[self.at..].chars().next()?;
            self.at += c.len_utf8();
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = self.peek()?;
                    self.at += e.is_ascii() as usize;
                    out.push(match e {
                        b'"' | b'\\' | b'/' => e as char,
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let a = self.hex()?;
                            // Nửa đầu của cặp surrogate: phải có nửa sau
                            let pair = if (0xD800..0xDC00).contains(&a) && self.s[self.at..].starts_with("\\u") {
                                self.at += 2;
                                vec![a, self.hex()?]
                            } else {
                                vec![a]
                            };
                            String::from_utf16(&pair).ok()?.chars().next()?
                        }
                        _ => return None,
                    });
                }
                c => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_nul_separated_utf16_with_escaped_json() {
        let b = request("báo \"cáo\" a\\b\t", 50);
        let u: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(String::from_utf16(&u).unwrap(), "api\0{\"v\":1,\"cmd\":\"search\",\"query\":\"báo \\\"cáo\\\" a\\\\b\\u0009\",\"limit\":50}\0");
    }
    #[test]
    fn parse_reads_hits() {
        let s = r#"{"v":1,"hits":[{"path":"C:\\docs\\B\u00e1o c\u00e1o \ud83d\ude00.pdf","is_dir":false,"size":12345},{"path":"C:\\docs","is_dir":true,"size":null}],"more":true,"total":128}"#;
        assert_eq!(parse(s).unwrap(), [
            Hit { path: "C:\\docs\\Báo cáo 😀.pdf".into(), dir: false, size: 12345 },
            Hit { path: "C:\\docs".into(), dir: true, size: 0 },
        ]);
        assert_eq!(parse(r#"{"v":1,"hits":[],"more":false,"total":0}"#).unwrap(), []);
    }
    /// Arke hứa chỉ thêm trường mới, và thứ tự trường có thể đổi.
    #[test]
    fn parse_ignores_unknown_fields_and_order() {
        let s = r#" { "extra" : {"hits":[1,-2.5e3,"]}"]} , "hits" : [ {"tags":["a",{}],"size":7,"is_dir":false,"path":"D:\\a.txt"} ] , "v" : 1 } "#;
        assert_eq!(parse(s).unwrap(), [Hit { path: "D:\\a.txt".into(), dir: false, size: 7 }]);
    }
    #[test]
    fn parse_rejects_errors_and_garbage() {
        let deep = "[".repeat(100_000);
        for s in ["", "\u{1}", "{", "[]", "null", r#"{"v":1,"error":{"code":"unavailable","message":"x"}}"#, r#"{"hits":[{"path":"C:"#, r#"{"hits":[]} x"#, r#"{"hits":["\ud800"]"#, &deep] {
            assert_eq!(parse(s), None, "{}", &s[..s.len().min(40)]);
        }
    }
}
