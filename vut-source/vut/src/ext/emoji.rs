//! Emoji và ký tự: gõ ":" rồi từ khoá, ví dụ ":cười", ":tim", ":->", ":dong".
use super::*;
use vut_core::emoji;

pub struct Emoji;

/// Phần từ khoá nếu câu hỏi đang gọi bộ chọn emoji.
fn wanted(raw: &str) -> Option<&str> {
    let t = raw.trim_start();
    if let Some(r) = t.strip_prefix(':') {
        return Some(r);
    }
    let f = vut_core::search::fold(t);
    for p in ["emoji ", "ky tu ", "bieu tuong ", "symbol "] {
        if f.starts_with(p) {
            // fold giữ nguyên số ký tự nên cắt theo số ký tự là đúng
            return Some(&t[t.char_indices().nth(p.chars().count()).map_or(t.len(), |c| c.0)..]);
        }
    }
    matches!(f.trim(), "emoji" | "ky tu" | "bieu tuong" | "ky tu dac biet").then_some("")
}

impl Extension for Emoji {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let Some(k) = wanted(q.raw) else {
            return if q.both("Emoji & symbols").is_some() || q.score("emoji").is_some() { vec![opener()] } else { vec![] };
        };
        let vi = vut_core::i18n::code() == "vi";
        emoji::search(k, 60).into_iter().enumerate().map(|(n, e)| {
            let (c1, c2) = (e.ch.to_string(), e.ch.to_string());
            let other = e.name(!vi);
            Item::new(format!("emoji:{}", e.ch), Icon::Text(e.ch.into()), e.name(vi), move || vec![
                act(tr("Paste"), { let c1 = c1.clone(); move |c| { c.op(Op::Paste(Clip::Text(c1.clone()))); } }),
                act(tr("Copy"), { let c2 = c2.clone(); move |c| { c.copy(c2.clone()).hide(); } }),
            ]).sub(other).tag(e.ch).section(tr("Emoji & symbols")).score(5000 - n as i32)
        }).collect()
    }
}

fn opener() -> Item {
    Item::new("cmd:emoji", Icon::Text("😀".into()), tr("Emoji & symbols"), || vec![act(tr("Open"), |c| { c.op(Op::Query(":".into())); })])
        .sub(tr("Type : then a word, like :smile or :arrow")).section(tr("Commands"))
}

#[cfg(test)]
mod tests {
    use super::wanted;
    #[test]
    fn trigger() {
        assert_eq!(wanted(":tim"), Some("tim"));
        assert_eq!(wanted("ký tự mũi tên"), Some("mũi tên"));
        assert_eq!(wanted("emoji"), Some(""));
        assert_eq!(wanted("notepad"), None);
    }
}
