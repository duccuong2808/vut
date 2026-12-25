//! Đổi chữ copy từ terminal (hoặc Markdown) thành HTML để dán vào Teams, Outlook, Word.
//!
//! Nhận dạng: bảng (kẻ khung │ ┌ ├, kiểu MySQL +---+, Markdown), tiêu đề, danh sách,
//! trích dẫn, khối code, chữ đậm, link; nối lại các dòng bị terminal ngắt.
//! Khác `markdown.rs` (dựng trang hướng dẫn): ở đây đầu vào là chữ trên màn hình, thụt lề và ngắt dòng lung tung.

use crate::selection::snippet;

/// Khung hẹp hơn mức này thì coi mỗi dòng là một dòng thật, không đoán chuyện ngắt dòng.
const MIN_WRAP: usize = 60;
const BARS: &str = "│┃║|";
const CORNERS: &str = "┌├└╭╰┏┣┗╔╠╚";
const RULE: &str = "─━═┄┈│┃║┌┬┐├┼┤└┴┘╭╮╰╯┏┳┓┣╋┫┗┻┛╔╦╗╠╬╣╚╩╝╞╪╡╒╤╕╘╧╛┡╇┩|+-=:";

// ---------- chữ ----------

/// Chữ chiếm hai ô trên terminal (Trung, Nhật, Hàn, emoji). Gần đúng theo East Asian Width.
fn wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F | 0x231A..=0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x2614..=0x2615 | 0x26A1 | 0x26D4
        | 0x2705 | 0x270A..=0x270B | 0x2728 | 0x274C | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797
        | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55 | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0xA4CF
        | 0xA960..=0xA97F | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF01..=0xFF60 | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F | 0x1F680..=0x1F6FF | 0x1F900..=0x1F9FF | 0x1FA70..=0x1FAFF | 0x20000..=0x3FFFD)
}
fn width(s: &str) -> usize {
    s.chars().map(|c| if wide(c) { 2 } else { 1 }).sum()
}
fn indent(s: &str) -> usize {
    s.chars().take_while(|c| c.is_whitespace()).count()
}

/// Nối hai đoạn bị ngắt dòng. Tiếng Nhật, Trung không có dấu cách nên nối liền.
fn join(a: &mut String, b: &str) {
    a.truncate(a.trim_end().len());
    let b = b.trim();
    if let (Some(x), Some(y)) = (a.chars().last(), b.chars().next()) {
        if !(wide(x) && wide(y)) {
            a.push(' ');
        }
    }
    a.push_str(b);
}

/// Thay cho `push_str`, vốn bị test của `i18n` hiểu nhầm là `tr`.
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
            c => out.push(c),
        }
    }
}

/// Độ dài địa chỉ web ở đầu `s`, không tính dấu câu dính ở cuối.
fn url_len(s: &str) -> Option<usize> {
    let head = ["https://", "http://"].into_iter().find(|h| s.starts_with(h))?.len();
    let end = s.find(|c: char| c.is_whitespace() || "<>\"'）」、。".contains(c)).unwrap_or(s.len());
    let n = s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']).len();
    (n > head).then_some(n)
}

/// `[chữ](địa chỉ)` ở đầu `s`: (chữ, địa chỉ, độ dài cả cụm).
fn md_link(s: &str) -> Option<(&str, &str, usize)> {
    let rest = s.strip_prefix('[')?;
    let m = rest.find(']').filter(|m| *m > 0)?;
    let url = rest[m + 1..].strip_prefix('(')?;
    let e = url.find(|c: char| c == ')' || c.is_whitespace())?;
    let url = &url[..e];
    let long = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    (!long.is_empty() && rest[m + 2 + e..].starts_with(')')).then_some((&rest[..m], url, m + e + 4))
}

/// Chữ đậm, code, link trong một dòng.
fn inline(s: &str, links: bool, out: &mut String) {
    // Code và link để riêng, chỗ của chúng trong `buf` là một ký tự \0 (đã bị loại khỏi đầu vào),
    // nhờ vậy dấu ** bên trong code không bị hiểu là chữ đậm, còn **chữ `code`** vẫn đậm.
    let (mut buf, mut parts) = (String::new(), Vec::new());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let mut n = c.len_utf8();
        let mut part = String::new();
        if let Some(e) = rest.strip_prefix('`').and_then(|r| r.find('`')).filter(|e| *e > 0) {
            put(&mut part, "<code>");
            esc(&rest[1..1 + e], &mut part);
            put(&mut part, "</code>");
            n = e + 2;
        } else if let Some((label, url, len)) = md_link(rest).filter(|_| links) {
            put(&mut part, "<a href=\"");
            esc(url, &mut part);
            put(&mut part, "\">");
            inline(label, false, &mut part);
            put(&mut part, "</a>");
            n = len;
        } else if let Some(len) = url_len(rest).filter(|_| links) {
            put(&mut part, "<a href=\"");
            esc(&rest[..len], &mut part);
            put(&mut part, "\">");
            esc(&rest[..len], &mut part);
            put(&mut part, "</a>");
            n = len;
        }
        if part.is_empty() {
            esc(&rest[..n], &mut buf);
        } else {
            buf.push('\0');
            parts.push(part);
        }
        rest = &rest[n..];
    }
    let mut parts = parts.into_iter();
    let mut fill = |s: &str, out: &mut String| for c in s.chars() {
        match c {
            '\0' => out.push_str(&parts.next().unwrap_or_default()),
            c => out.push(c),
        }
    };
    let mut rest = buf.as_str();
    while let Some(a) = rest.find("**") {
        // Ít nhất một ký tự ở giữa
        let Some(c) = rest[a + 2..].chars().next() else { break };
        let Some(e) = rest[a + 2 + c.len_utf8()..].find("**").map(|e| a + 2 + c.len_utf8() + e) else { break };
        fill(&rest[..a], out);
        put(out, "<b>");
        fill(&rest[a + 2..e], out);
        put(out, "</b>");
        rest = &rest[e + 2..];
    }
    fill(rest, out);
}

// ---------- nhận dạng dòng ----------

fn is_table(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with(|c| BARS.contains(c) || CORNERS.contains(c)) || t.strip_prefix('+').is_some_and(|r| r.chars().take_while(|c| "-=+".contains(*c)).count() >= 2)
}
fn is_rule(s: &str) -> bool {
    s.chars().all(|c| c.is_whitespace() || RULE.contains(c)) && s.contains(['─', '━', '═', '-', '='])
}
fn is_hr(s: &str) -> bool {
    let t = s.trim();
    t.chars().next().is_some_and(|f| "-*_─━".contains(f) && t.chars().all(|c| c == f)) && t.chars().count() >= 3
}
fn is_fence(s: &str) -> bool {
    s.trim_start().starts_with("```")
}
fn heading(s: &str) -> Option<(usize, &str)> {
    let t = s.trim_start_matches('#');
    let n = s.len() - t.len();
    ((1..=6).contains(&n) && t.starts_with(char::is_whitespace)).then(|| (n, t.trim_start()))
}
fn quote(s: &str) -> Option<&str> {
    let t = s.trim_start().strip_prefix(['>', '▎'])?;
    Some(t.strip_prefix(char::is_whitespace).unwrap_or(t))
}

/// Một mục danh sách. `num`: số thứ tự, None = gạch đầu dòng.
struct Entry { indent: usize, num: Option<u32>, text: String }
fn item(s: &str) -> Option<Entry> {
    let t = s.trim_start();
    let digits = t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (num, rest) = if digits > 0 {
        (Some(t[..digits].parse().ok()?), t[digits..].strip_prefix(['.', ')'])?)
    } else {
        (None, t.strip_prefix(['-', '*', '•', '◦', '▪'])?)
    };
    rest.starts_with(char::is_whitespace).then(|| Entry { indent: indent(s), num, text: rest.trim_start().into() })
}
fn starts_block(s: &str) -> bool {
    s.is_empty() || is_table(s) || item(s).is_some() || heading(s).is_some() || quote(s).is_some() || is_hr(s) || is_fence(s)
}

// ---------- bảng ----------

fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let Some(bar) = line.chars().next() else { return vec![] };
    let body = &line[bar.len_utf8()..];
    let body = body.strip_suffix(bar).unwrap_or(body);
    let mut out = vec![String::new()];
    let mut it = body.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' && bar == '|' && it.peek() == Some(&'|') {
            it.next();
            out.last_mut().unwrap().push('|');
        } else if c == bar {
            out.push(String::new());
        } else {
            out.last_mut().unwrap().push(c);
        }
    }
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// Gộp dòng `row` vào hàng `into`, từng ô một.
fn merge(into: &mut Vec<String>, row: &[String]) {
    into.resize(into.len().max(row.len()), String::new());
    for (a, b) in into.iter_mut().zip(row) {
        join(a, b);
    }
}

fn table(lines: &[String], out: &mut String) {
    // Có dòng mang chữ mà không mở đầu bằng vạch đứng: cây thư mục (├── src), khung có tiêu đề… không phải bảng
    if lines.iter().any(|l| !is_rule(l) && !l.trim_start().starts_with(|c| BARS.contains(c))) {
        return pre(lines, out);
    }
    let mut groups: Vec<Vec<Vec<String>>> = vec![vec![]];
    for l in lines {
        if is_rule(l) { groups.push(vec![]) } else { groups.last_mut().unwrap().push(cells(l)) }
    }
    groups.retain(|g| !g.is_empty());
    let head = groups.len() > 1;
    let mut rows: Vec<Vec<String>> = vec![];
    let whole = |g: &[Vec<String>]| {
        let mut r = vec![];
        g.iter().for_each(|l| merge(&mut r, l));
        r
    };
    if groups.len() > 2 {
        // Mỗi hàng có đường kẻ riêng: các dòng giữa hai đường kẻ là một hàng bị ngắt dòng
        rows.extend(groups.iter().map(|g| whole(g)));
    } else if let Some((body, first)) = groups.split_last() {
        // Chỉ có đường kẻ dưới tiêu đề: mỗi dòng là một hàng, ô đầu trống là phần nối của hàng trên
        rows.extend(first.iter().map(|g| whole(g)));
        let start = rows.len();
        for r in body {
            let more = rows.len() > start && r[0].is_empty() && r.iter().any(|c| !c.is_empty());
            match rows.last_mut().filter(|_| more) {
                Some(last) => merge(last, r),
                None => rows.push(r.clone()),
            }
        }
    }
    let Some(size) = rows.iter().map(Vec::len).max() else { return };
    put(out, "<table border=\"1\" cellpadding=\"6\" style=\"border-collapse:collapse\">");
    for (i, r) in rows.iter().enumerate() {
        let tag = if head && i == 0 { "th" } else { "td" };
        put(out, "<tr>");
        for n in 0..size {
            *out += &format!("<{tag}>");
            inline(r.get(n).map_or("", |c| c), true, out);
            *out += &format!("</{tag}>");
        }
        put(out, "</tr>");
    }
    put(out, "</table>");
}

// ---------- khối ----------

fn pre(lines: &[String], out: &mut String) {
    put(out, "<pre>");
    esc(&lines.join("\n"), out);
    put(out, "</pre>");
}

fn list(items: &[Entry], out: &mut String) {
    let mut stack: Vec<(usize, &str)> = vec![];
    let close = |t: &str, out: &mut String| *out += &format!("</li></{t}>");
    for i in items {
        let tag = if i.num.is_some() { "ol" } else { "ul" };
        while let Some(t) = stack.pop_if(|t| i.indent < t.0 || i.indent == t.0 && tag != t.1) {
            close(t.1, out);
        }
        if stack.last().is_some_and(|t| i.indent <= t.0) {
            put(out, "</li>");
        } else {
            match i.num.filter(|n| *n != 1) {
                Some(n) => *out += &format!("<ol start=\"{n}\">"),
                None => *out += &format!("<{tag}>"),
            }
            stack.push((i.indent, tag));
        }
        put(out, "<li>");
        inline(&i.text, true, out);
    }
    while let Some(t) = stack.pop() {
        close(t.1, out);
    }
}

/// Terminal đã ngắt `line` nếu từ đầu của dòng sau không còn chỗ ở dòng này.
fn wrapped(line: &str, next: &str, wrap: usize) -> bool {
    if wrap < MIN_WRAP || line.ends_with(['.', ':', '!', '?', ';', '。', '：', '！', '？']) {
        return false;
    }
    let first = match next.trim_start().chars().next() {
        Some(c) if wide(c) => 2, // chữ Nhật, Trung ngắt được ở bất kỳ đâu
        _ => width(next.split_whitespace().next().unwrap_or("")),
    };
    width(line) + 1 + first > wrap
}

fn lines_html<'a>(lines: impl Iterator<Item = &'a str>, out: &mut String) {
    for (i, l) in lines.enumerate() {
        if i > 0 { put(out, "<br>"); }
        inline(l, true, out);
    }
}

fn paragraph(lines: &[String], wrap: usize, out: &mut String) {
    let mut v: Vec<String> = vec![];
    for (i, l) in lines.iter().enumerate() {
        match v.last_mut() {
            Some(last) if wrapped(&lines[i - 1], l, wrap) => join(last, l),
            _ => v.push(l.trim().into()),
        }
    }
    put(out, "<p>");
    lines_html(v.iter().map(String::as_str), out);
    put(out, "</p>");
}

// ---------- cả đoạn ----------

/// Bỏ mã màu và mã liên kết của terminal, đổi tab thành dấu cách, tách dòng.
fn plain(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    let (mut out, mut line, mut col) = (vec![], String::new(), 0);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' if it.next_if_eq(&'[').is_some() => while it.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            '\x1b' if it.next_if_eq(&']').is_some() => while let Some(c) = it.next() {
                if c == '\x07' || c == '\x1b' && it.next_if_eq(&'\\').is_some() { break; }
            },
            '\0' | '\x1b' => {}
            '\n' | '\r' => { out.push(std::mem::take(&mut line)); col = 0; }
            '\t' => for _ in 0..4 - col % 4 { line.push(' '); col += 1; },
            c => { line.push(c); col += 1; }
        }
    }
    out.push(line);
    out
}

fn clean(text: &str) -> Vec<String> {
    let mut v = plain(text);
    for l in &mut v {
        // Dấu ● / ⏺ là ký hiệu đầu câu trả lời của Claude Code
        let lead = l.len() - l.trim_start().len();
        if let Some(r) = l[lead..].strip_prefix("● ").or_else(|| l[lead..].strip_prefix("⏺ ")) {
            *l = format!("{}  {r}", &l[..lead]);
        }
        l.truncate(l.trim_end().len());
    }
    // Dòng đầu hay bị thiếu thụt lề do bôi đen từ giữa dòng, nên tính theo các dòng sau
    let filled: Vec<usize> = v.iter().filter(|l| !l.is_empty()).map(|l| indent(l)).collect();
    let cut = filled.iter().skip((filled.len() > 1) as usize).min().copied().unwrap_or(0);
    v.iter().map(|l| l.chars().skip(cut.min(indent(l))).collect()).collect()
}

/// HTML chỉ gồm ký tự ASCII, chưa bọc `<html>`. Rỗng nếu `text` không có chữ nào.
pub fn convert(text: &str) -> String {
    let v = clean(text);
    let wrap = v.iter().filter(|l| !is_table(l)).map(|l| width(l)).max().unwrap_or(0);
    let mut out = String::new();
    let mut i = 0;
    while i < v.len() {
        let l = &v[i];
        if l.is_empty() {
            i += 1;
            continue;
        }
        let before = out.len();
        if before > 0 { out.push('\n'); }
        // Số dòng liền nhau từ `i` thoả điều kiện
        let run = |f: &dyn Fn(&str) -> bool| i + v[i..].iter().take_while(|l| f(l)).count();
        if is_fence(l) {
            let end = i + 1 + v[i + 1..].iter().take_while(|l| !is_fence(l)).count();
            pre(&v[i + 1..end], &mut out);
            i = end + 1;
        } else if is_table(l) {
            let end = run(&is_table);
            table(&v[i..end], &mut out);
            // Chỉ có đường kẻ, không có hàng nào
            if out.ends_with('\n') { out.truncate(before); }
            i = end;
        } else if is_hr(l) {
            put(&mut out, "<hr>");
            i += 1;
        } else if let Some((n, title)) = heading(l) {
            let n = n.min(3);
            out += &format!("<h{n}>");
            inline(title, true, &mut out);
            out += &format!("</h{n}>");
            i += 1;
        } else if quote(l).is_some() {
            let end = run(&|l| quote(l).is_some());
            put(&mut out, "<blockquote>");
            lines_html(v[i..end].iter().filter_map(|l| quote(l)), &mut out);
            put(&mut out, "</blockquote>");
            i = end;
        } else if let Some(first) = item(l) {
            let mut items = vec![first];
            i += 1;
            while i < v.len() {
                let last = items.last_mut().unwrap();
                if let Some(e) = item(&v[i]) {
                    items.push(e);
                } else if !starts_block(&v[i]) && indent(&v[i]) > last.indent {
                    join(&mut last.text, &v[i]);
                } else if !(v[i].is_empty() && v.get(i + 1).is_some_and(|l| item(l).is_some())) {
                    break;
                }
                i += 1;
            }
            list(&items, &mut out);
        } else {
            let end = i + 1 + v[i + 1..].iter().take_while(|l| !starts_block(l)).count();
            paragraph(&v[i..end], wrap, &mut out);
            i = end;
        }
    }
    // Chỉ dùng ASCII để tiếng Việt, tiếng Nhật không bị lỗi chữ ở ứng dụng đọc sai bảng mã của clipboard
    let mut ascii = String::with_capacity(out.len());
    for c in out.chars() {
        if c.is_ascii() { ascii.push(c) } else { ascii += &format!("&#{};", c as u32) }
    }
    ascii
}

/// Vài chữ đầu trên một dòng để người dùng nhận ra text, bỏ khung kẻ bảng và mã màu.
pub fn preview(text: &str, max: usize) -> String {
    // Chỉ cần phần đầu, text có thể rất dài
    let head: String = text.trim_start().chars().take(4000).collect();
    let words: Vec<String> = clean(&head).iter().filter(|l| !is_rule(l) && !is_fence(l))
        .map(|l| l.chars().map(|c| if BARS.contains(c) || RULE.contains(c) && !c.is_ascii() { ' ' } else { c }).collect()).collect();
    match snippet(&words.join(" "), max) {
        s if s.is_empty() => snippet(&head, max),
        s => s,
    }
}

/// Bọc HTML theo định dạng "HTML Format" của clipboard Windows (phần đầu ghi vị trí byte).
pub fn cf_html(fragment: &str) -> String {
    const BEFORE: &str = "<html><body>\r\n<!--StartFragment-->";
    const AFTER: &str = "<!--EndFragment-->\r\n</body></html>";
    let head = |a: usize, b: usize, c: usize, d: usize| format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n");
    let start = head(0, 0, 0, 0).len();
    let first = start + BEFORE.len();
    let last = first + fragment.len();
    head(start, last + AFTER.len(), first, last) + BEFORE + fragment + AFTER
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "<table border=\"1\" cellpadding=\"6\" style=\"border-collapse:collapse\">";
    /// Kết quả với ký tự ngoài ASCII viết lại như thường, cho dễ đọc.
    fn html(s: &str) -> String {
        let h = convert(s);
        assert!(h.is_ascii(), "{h}");
        let mut out = String::new();
        let mut rest = h.as_str();
        while let Some(i) = rest.find("&#") {
            let e = i + rest[i..].find(';').unwrap();
            out += &rest[..i];
            out.push(char::from_u32(rest[i + 2..e].parse().unwrap()).unwrap());
            rest = &rest[e + 1..];
        }
        out + rest
    }

    #[test]
    fn markdown_table() {
        assert_eq!(html("| Tên | Giá |\n|---|---:|\n| Bút | a \\| b |\n| Vở |"),
            format!("{T}<tr><th>Tên</th><th>Giá</th></tr><tr><td>Bút</td><td>a | b</td></tr><tr><td>Vở</td><td></td></tr></table>"));
    }
    #[test]
    fn mysql_table() {
        assert_eq!(html("+----+------+\n| id | name |\n+----+------+\n|  1 | An   |\n|  2 | Bình |\n+----+------+\n2 rows in set"),
            format!("{T}<tr><th>id</th><th>name</th></tr><tr><td>1</td><td>An</td></tr><tr><td>2</td><td>Bình</td></tr></table>\n<p>2 rows in set</p>"));
    }
    #[test]
    fn boxed_table_joins_wrapped_cells() {
        // Có đường kẻ giữa các hàng
        assert_eq!(html("  ┌─────┬───────┐\n  │ Mục │ Mô tả │\n  ├─────┼───────┤\n  │ A   │ dòng  │\n  │     │ dài   │\n  ├─────┼───────┤\n  │ B   │ 日本  │\n  │     │ 語    │\n  └─────┴───────┘"),
            format!("{T}<tr><th>Mục</th><th>Mô tả</th></tr><tr><td>A</td><td>dòng dài</td></tr><tr><td>B</td><td>日本語</td></tr></table>"));
        // Chỉ có đường kẻ dưới tiêu đề
        assert_eq!(html("│ Mục │ Mô tả │\n├─────┼───────┤\n│ A   │ dòng  │\n│     │ dài   │\n│ B   │ x     │"),
            format!("{T}<tr><th>Mục</th><th>Mô tả</th></tr><tr><td>A</td><td>dòng dài</td></tr><tr><td>B</td><td>x</td></tr></table>"));
    }
    #[test]
    fn directory_tree_keeps_every_line() {
        assert_eq!(html("├── src\n│   ├── main.rs\n└── README.md"), "<pre>├── src\n│   ├── main.rs\n└── README.md</pre>");
        assert_eq!(html("╭─ Hỏi ─╮\n│ a     │\n╰───────╯"), "<pre>╭─ Hỏi ─╮\n│ a     │\n╰───────╯</pre>");
    }
    #[test]
    fn lists() {
        assert_eq!(html("- a\n  - b\n    tiếp\n- c"), "<ul><li>a<ul><li>b tiếp</li></ul></li><li>c</li></ul>");
        assert_eq!(html("3. ba\n\n4. bốn\n\nxong"), "<ol start=\"3\"><li>ba</li><li>bốn</li></ol>\n<p>xong</p>");
        assert_eq!(html("1. a\n- b"), "<ol><li>a</li></ol><ul><li>b</li></ul>");
        assert_eq!(html("- a\n    - b\n  - c\n- d"), "<ul><li>a<ul><li>b</li></ul><ul><li>c</li></ul></li><li>d</li></ul>");
        // Không phải danh sách
        assert_eq!(html("-5 độ\n3.14"), "<p>-5 độ<br>3.14</p>");
        assert_eq!(html("99999999999. x"), "<p>99999999999. x</p>");
    }
    #[test]
    fn headings_quotes_rules_and_code() {
        assert_eq!(html("# A\n#### B\n---\n> x\n> y\n#hash"), "<h1>A</h1>\n<h3>B</h3>\n<hr>\n<blockquote>x<br>y</blockquote>\n<p>#hash</p>");
        assert_eq!(html("```rust\nif a < b {\n    **c**\n}\n```\nhết"), "<pre>if a &lt; b {\n    **c**\n}</pre>\n<p>hết</p>");
        assert_eq!(html("a\n+----+\n\nb\n|---|"), "<p>a</p>\n<p>b</p>");
        assert_eq!(html("```\nchưa đóng"), "<pre>chưa đóng</pre>");
    }
    #[test]
    fn inline_marks() {
        assert_eq!(html("**đậm** và `a<b **c**`"), "<p><b>đậm</b> và <code>a&lt;b **c**</code></p>");
        assert_eq!(html("**chạy `x`** ** 5 `` *"), "<p><b>chạy <code>x</code></b> ** 5 `` *</p>");
        assert_eq!(html("xem https://a.vn/x?a=1&b=2, (http://b.vn)."),
            "<p>xem <a href=\"https://a.vn/x?a=1&amp;b=2\">https://a.vn/x?a=1&amp;b=2</a>, (<a href=\"http://b.vn\">http://b.vn</a>).</p>");
        assert_eq!(html("[**tài** `liệu`](https://a.vn) [x](javascript:y) https://"),
            "<p><a href=\"https://a.vn\"><b>tài</b> <code>liệu</code></a> [x](javascript:y) https://</p>");
        assert_eq!(html("<script>\"&\0"), "<p>&lt;script&gt;&quot;&amp;</p>");
    }
    #[test]
    fn terminal_noise() {
        assert_eq!(html("\x1b[1;31mlỗi\x1b[0m \x1b]8;;https://a.vn\x1b\\link\x1b]8;;\x07"), "<p>lỗi link</p>");
        // Dòng đầu thiếu thụt lề do bôi đen từ giữa dòng; ● là dấu của Claude Code
        assert_eq!(html("● Xong:\r\n  - a\r\n    - b\r\n"), "<p>Xong:</p>\n<ul><li>a<ul><li>b</li></ul></li></ul>");
        assert_eq!(html("a\tb"), "<p>a   b</p>");
        assert_eq!(html(" \n\t\n"), "");
        assert_eq!(html(""), "");
        assert_eq!(html("\x1b[12"), "");
    }
    #[test]
    fn joins_lines_the_terminal_wrapped() {
        let a = "Đây là một câu khá dài được terminal tự ngắt vì đã hết chỗ ở"; // 60 cột
        assert_eq!(width(a), 60);
        assert_eq!(html(&format!("{a}\ncuối dòng.\nDòng riêng")), format!("<p>{a} cuối dòng.<br>Dòng riêng</p>"));
        // Dòng ngắn thì giữ nguyên từng dòng
        assert_eq!(html("một\nhai"), "<p>một<br>hai</p>");
        let j = "あ".repeat(35);
        assert_eq!(html(&format!("{j}\nいう")), format!("<p>{j}いう</p>"));
    }
    #[test]
    fn preview_shows_words_not_borders() {
        assert_eq!(preview("┌───┬───┐\n│ Tên │ Giá │\n├───┼───┤\n│ Bút │ 5 │", 60), "Tên Giá Bút 5");
        assert_eq!(preview("+----+\n| id |\n+----+\n|  1 |", 60), "id 1");
        assert_eq!(preview("├── src\n│   └── a-b.rs", 60), "src a-b.rs");
        assert_eq!(preview("\x1b[31m● Xong\x1b[0m\n\n```\nx = 1:2\n```", 60), "Xong x = 1:2");
        assert_eq!(preview("một hai ba bốn", 7), "một hai…");
        assert_eq!(preview("+----+", 60), "+----+");
    }
    #[test]
    fn clipboard_header_points_at_the_fragment() {
        let s = cf_html(&convert("**Tiếng Việt**"));
        let at = |k: &str| s[s.find(k).unwrap() + k.len()..][..10].parse::<usize>().unwrap();
        assert!(s[at("StartFragment:")..at("EndFragment:")].starts_with("<p><b>Ti&#7871;ng"));
        assert!(s[at("StartFragment:")..at("EndFragment:")].ends_with("</b></p>"));
        assert!(s[at("StartHTML:")..].starts_with("<html>"));
        assert_eq!(at("EndHTML:"), s.len());
    }
}
