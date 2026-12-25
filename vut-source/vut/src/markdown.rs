//! Markdown tối giản sang HTML, đủ cho file hướng dẫn: tiêu đề, đoạn, danh sách, bảng,
//! khối code, trích dẫn, đường kẻ, và `code` / **đậm** / *nghiêng* / [liên kết](url).
//! Mọi chữ đều được escape, nên không có HTML nào từ file nguồn lọt vào trang.

fn put(out: &mut String, s: &str) {
    out.push_str(s)
}

fn esc(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => put(out, "&amp;"),
            '<' => put(out, "&lt;"),
            '>' => put(out, "&gt;"),
            '"' => put(out, "&quot;"),
            _ => out.push(c),
        }
    }
}

fn inline(s: &str, out: &mut String) {
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c == '`' {
            if let Some(e) = after.find('`') {
                put(out, "<code>");
                esc(&after[..e], out);
                put(out, "</code>");
                rest = &after[e + 1..];
                continue;
            }
        } else if rest.starts_with("**") {
            if let Some(e) = rest[2..].find("**") {
                put(out, "<strong>");
                inline(&rest[2..2 + e], out);
                put(out, "</strong>");
                rest = &rest[4 + e..];
                continue;
            }
        } else if c == '*' {
            if let Some(e) = after.find('*').filter(|&e| e > 0) {
                put(out, "<em>");
                inline(&after[..e], out);
                put(out, "</em>");
                rest = &after[e + 1..];
                continue;
            }
        } else if c == '[' {
            if let Some(m) = after.find("](") {
                if let Some(e) = after[m + 2..].find(')') {
                    let url = &after[m + 2..m + 2 + e];
                    // Chỉ cho liên kết web; liên kết tới file khác trong mã nguồn thì giữ chữ
                    if url.starts_with("https://") || url.starts_with("http://") {
                        put(out, "<a href=\"");
                        esc(url, out);
                        put(out, "\">");
                        inline(&after[..m], out);
                        put(out, "</a>");
                    } else {
                        inline(&after[..m], out);
                    }
                    rest = &after[m + 3 + e..];
                    continue;
                }
            }
        }
        esc(&rest[..c.len_utf8()], out);
        rest = after;
    }
}

fn cells(line: &str) -> Vec<&str> {
    let t = line.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').map(str::trim).collect()
}
fn is_rule_row(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// Phần thân HTML (không có <html>).
pub fn body(md: &str) -> String {
    let lines: Vec<&str> = md.lines().collect();
    let mut buf = String::new();
    let out = &mut buf;
    let mut i = 0;
    let mut para: Vec<&str> = vec![];
    let flush = |para: &mut Vec<&str>, out: &mut String| {
        if !para.is_empty() {
            put(out, "<p>");
            inline(&para.join(" "), out);
            put(out, "</p>\n");
            para.clear();
        }
    };
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        if t.starts_with("```") {
            flush(&mut para, out);
            put(out, "<pre><code>");
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                esc(lines[i], out);
                out.push('\n');
                i += 1;
            }
            put(out, "</code></pre>\n");
        } else if t.is_empty() {
            flush(&mut para, out);
        } else if t == "---" {
            flush(&mut para, out);
            put(out, "<hr>\n");
        } else if let Some(n) = (1..=4).find(|&n| t.starts_with(&format!("{} ", "#".repeat(n)))) {
            flush(&mut para, out);
            put(out, &format!("<h{n}>"));
            inline(&t[n + 1..], out);
            put(out, &format!("</h{n}>\n"));
        } else if t.starts_with('|') && lines.get(i + 1).is_some_and(|n| is_rule_row(n)) {
            flush(&mut para, out);
            put(out, "<table>\n<thead><tr>");
            for c in cells(t) {
                put(out, "<th>");
                inline(c, out);
                put(out, "</th>");
            }
            put(out, "</tr></thead>\n<tbody>\n");
            i += 2;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                put(out, "<tr>");
                for c in cells(lines[i]) {
                    put(out, "<td>");
                    inline(c, out);
                    put(out, "</td>");
                }
                put(out, "</tr>\n");
                i += 1;
            }
            put(out, "</tbody>\n</table>\n");
            continue;
        } else if t.starts_with("> ") || t == ">" {
            flush(&mut para, out);
            put(out, "<blockquote>");
            let mut q = vec![];
            while i < lines.len() && lines[i].trim().starts_with('>') {
                q.push(lines[i].trim().trim_start_matches('>').trim());
                i += 1;
            }
            inline(&q.join(" "), out);
            put(out, "</blockquote>\n");
            continue;
        } else if t.starts_with("- ") || ordered(t).is_some() {
            flush(&mut para, out);
            let tag = if t.starts_with("- ") { "ul" } else { "ol" };
            put(out, &format!("<{tag}>\n"));
            while i < lines.len() {
                let t = lines[i].trim();
                let item = if tag == "ul" { t.strip_prefix("- ") } else { ordered(t) };
                let Some(item) = item else { break };
                put(out, "<li>");
                inline(item, out);
                put(out, "</li>\n");
                i += 1;
            }
            put(out, &format!("</{tag}>\n"));
            continue;
        } else {
            para.push(t);
        }
        i += 1;
    }
    flush(&mut para, out);
    buf
}

/// "1. chữ" → "chữ"
fn ordered(t: &str) -> Option<&str> {
    let d = t.find(". ")?;
    (d > 0 && t[..d].chars().all(|c| c.is_ascii_digit())).then(|| &t[d + 2..])
}

/// Trang HTML hoàn chỉnh, tự theo chế độ sáng/tối của hệ thống, không tải gì từ mạng.
pub fn page(title: &str, md: &str) -> String {
    let mut t = String::new();
    esc(title, &mut t);
    format!(
        r#"<!DOCTYPE html>
<html lang="vi"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{t}</title>
<style>
:root {{ color-scheme: light dark; --bg:#f7f8fa; --card:#fff; --text:#16191d; --dim:#5b636d; --line:#e2e6eb; --accent:#0a6fdb; --code:#eef1f5; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#111418; --card:#191d22; --text:#e9edf1; --dim:#9aa4af; --line:#2a3038; --accent:#6cb6ff; --code:#232930; }} }}
* {{ box-sizing: border-box; }}
body {{ margin:0; background:var(--bg); color:var(--text); font:16px/1.65 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; }}
main {{ max-width: 860px; margin: 0 auto; padding: 48px 28px 80px; }}
h1 {{ font-size: 2.1rem; line-height:1.2; margin: 0 0 12px; }}
h2 {{ font-size: 1.35rem; margin: 44px 0 12px; padding-top: 8px; }}
h3 {{ font-size: 1.08rem; margin: 28px 0 8px; }}
p, li {{ color: var(--text); }}
a {{ color: var(--accent); }}
hr {{ border: 0; border-top: 1px solid var(--line); margin: 32px 0; }}
code {{ font-family: "Cascadia Mono", Consolas, monospace; font-size: .9em; background: var(--code); padding: .12em .4em; border-radius: 5px; }}
pre {{ background: var(--card); border: 1px solid var(--line); border-radius: 10px; padding: 14px 18px; overflow-x: auto; }}
pre code {{ background: none; padding: 0; font-size: .92em; line-height: 1.7; }}
table {{ width: 100%; border-collapse: collapse; background: var(--card); border: 1px solid var(--line); border-radius: 10px; overflow: hidden; margin: 12px 0; }}
th, td {{ text-align: left; vertical-align: top; padding: 9px 14px; border-bottom: 1px solid var(--line); }}
th {{ font-weight: 600; color: var(--dim); font-size: .88rem; }}
tr:last-child td {{ border-bottom: 0; }}
td:first-child {{ white-space: nowrap; }}
blockquote {{ margin: 16px 0; padding: 10px 16px; border-left: 3px solid var(--accent); background: var(--card); border-radius: 0 8px 8px 0; color: var(--dim); }}
</style></head>
<body><main>
{}</main></body></html>
"#,
        body(md)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts() {
        let md = "# Tiêu đề\n\nĐoạn **đậm** và *nghiêng* với `a<b` và [web](https://x.vn) [file](a.md).\nnối dòng\n\n- một\n- hai\n\n1. đầu\n2. sau\n\n| Phím | Việc |\n|---|---|\n| `Esc` | Ẩn |\n\n```\nx < 1\n```\n\n> ghi chú\n\n---\n<script>";
        let h = body(md);
        assert!(h.contains("<h1>Tiêu đề</h1>"));
        assert!(h.contains("<strong>đậm</strong>") && h.contains("<em>nghiêng</em>"));
        assert!(h.contains("<code>a&lt;b</code>"));
        assert!(h.contains("<a href=\"https://x.vn\">web</a>") && h.contains(" file."));
        assert!(h.contains("với <code>a&lt;b</code> và"));
        assert!(h.contains("nối dòng</p>"));
        assert!(h.contains("<ul>\n<li>một</li>\n<li>hai</li>\n</ul>"));
        assert!(h.contains("<ol>\n<li>đầu</li>\n<li>sau</li>\n</ol>"));
        assert!(h.contains("<th>Phím</th><th>Việc</th>") && h.contains("<td><code>Esc</code></td><td>Ẩn</td>"));
        assert!(h.contains("<pre><code>x &lt; 1\n</code></pre>"));
        assert!(h.contains("<blockquote>ghi chú</blockquote>") && h.contains("<hr>"));
        assert!(!h.contains("<script>"));
        let p = page("Hướng dẫn", "# A");
        assert!(p.starts_with("<!DOCTYPE html>") && p.contains("<title>Hướng dẫn</title>"));
    }

    #[test]
    fn guide_file() {
        let h = body(include_str!("../HUONG-DAN.md"));
        assert_eq!(h.matches("<table>").count(), include_str!("../HUONG-DAN.md").matches("\n|---").count(), "các bảng phải được nhận ra");
        assert!(h.matches("<h2>").count() >= 12);
        assert!(!h.contains("|---"));
    }
}
