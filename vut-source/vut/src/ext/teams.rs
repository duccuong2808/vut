//! Đổi text thành bảng, danh sách, tiêu đề… để dán vào Teams. Cách nhận dạng nằm ở `vut_core::teams`.
use super::*;
use crate::win::clip;
use vut_core::teams::{convert, preview};

/// Text sẽ đổi. Lệnh đổi đúng text đang hiện ở dòng xem trước, kể cả khi clipboard vừa thay đổi.
#[derive(Clone)]
enum From {
    Selection(Rc<str>),
    Clipboard(Rc<str>),
    /// Clipboard trống, chứa ảnh/file, hoặc nội dung riêng tư.
    Nothing,
    Held,
}

pub struct Teams {
    sh: Sh,
    /// Clipboard đã đọc, kèm số thứ tự của Windows để biết khi nào phải đọc lại.
    seen: Option<(u32, From)>,
}

const NAME: &str = mark("Convert for Teams");

fn run(c: &mut Cx, from: &From, paste: bool) {
    let text = match from {
        From::Selection(t) | From::Clipboard(t) => t,
        From::Nothing => { c.toast(tr("No text to convert: select or copy some first")); return; }
        From::Held => { c.toast(tr("Another app is holding the clipboard, try again")).refresh(); return; }
    };
    let clip = Clip::Html { html: convert(text), text: text.to_string() };
    if paste {
        c.op(Op::Paste(clip));
    } else {
        // Báo trước rồi mới ghi, để lỗi ghi clipboard (nếu có) thay được dòng báo này
        c.toast(tr("Converted, press Ctrl+V in Teams")).op(Op::Copy(clip));
    }
}

fn item(q: &Query, score: i32, from: From) -> Item {
    // Vừa mở Vụt với text đang bôi đen: đứng chung nhóm với các việc khác cho text đó
    let (key, section) = match from {
        From::Selection(_) if q.empty() => ("sel:teams", tr("Selected text")),
        _ => ("cmd:teams", tr("Commands")),
    };
    let about = |label: String, t: &str| match t.trim().lines().count() {
        0 | 1 => label,
        n => format!("{label} · {}", tn(n, "{} line", "{} lines")),
    };
    let sub = match &from {
        From::Selection(t) => about(tf("Selected text: “{}”", &[&preview(t, 60)]), t),
        From::Clipboard(t) => about(tf("In clipboard: “{}”", &[&preview(t, 60)]), t),
        From::Nothing => tr("No text to convert: select or copy some first").into(),
        From::Held => tr("Another app is holding the clipboard, try again").into(),
    };
    Item::new(key, Icon::Glyph(Glyph::Text, Hue::Tim), tr(NAME), move || {
        let go = |label: &str, paste: bool| {
            let from = from.clone();
            act(label, move |c| run(c, &from, paste))
        };
        let mut v = vec![go(tr("Convert and copy"), false)];
        // Text đang bôi đen thì không có Dán: sẽ dán đè lên chính nó, hoặc chạy nhầm lệnh trong terminal
        if let From::Clipboard(_) = from {
            v.push(go(tr("Convert and paste"), true));
        }
        v
    }).sub(sub).section(section).score(score)
}

impl Teams {
    pub fn new(sh: Sh) -> Teams { Teams { sh, seen: None } }

    fn from(&mut self) -> From {
        if let Some(t) = self.sh.selection.borrow().as_deref() {
            return From::Selection(t.into());
        }
        let n = clip::sequence();
        if let Some((_, f)) = self.seen.as_ref().filter(|s| s.0 == n) {
            return f.clone();
        }
        let f = match clip::text(&self.sh.clip_ignored()) {
            Ok(Some(t)) => From::Clipboard(t.into()),
            Ok(None) => From::Nothing,
            Err(clip::Held) => return From::Held,
        };
        self.seen = Some((n, f.clone()));
        f
    }
}

impl Extension for Teams {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let score = q.both(NAME).or_else(|| q.score("teams outlook word html markdown format").map(|s| s - 50));
        score.map(|s| item(q, s, self.from())).into_iter().collect()
    }
    fn on_hide(&mut self) { self.seen = None; }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::shared, *};

    /// (html, text gốc) mà hành động đầu tiên đưa vào clipboard.
    fn copied(i: &Item) -> (String, String) {
        let mut c = Cx::default();
        ((i.actions)()[0].run)(&mut c);
        match c.ops.pop() {
            Some(Op::Copy(Clip::Html { html, text })) => (html, text),
            _ => panic!("{}", i.sub),
        }
    }

    #[test]
    fn selected_text_wins_over_the_clipboard() {
        let sh = shared("teams-sel");
        *sh.selection.borrow_mut() = Some("# Tiêu đề\n- a".into());
        let mut t = Teams::new(sh.clone());
        for (q, key) in [("", "sel:teams"), ("teams", "cmd:teams"), ("doi dinh dang", "cmd:teams")] {
            let v = t.root(&Query::new(q));
            assert_eq!(v.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), [key]);
            assert_eq!((v[0].actions)().len(), 1);
            assert_eq!(v[0].sub, "Selected text: “# Tiêu đề - a” · 2 lines");
            assert_eq!(copied(&v[0]), ("<h1>Ti&#234;u &#273;&#7873;</h1>\n<ul><li>a</li></ul>".into(), "# Tiêu đề\n- a".into()));
        }
        assert!(t.root(&Query::new("zzqx")).is_empty());
        assert!(t.find("cmd:teams").is_some_and(|i| i.aliasable()));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn clipboard_shows_what_will_be_converted() {
        let q = Query::new("");
        let i = item(&q, 0, From::Clipboard("┌────┐\n│ Tên │\n├────┤\n│ An │\n└────┘".into()));
        assert_eq!((i.key.as_str(), i.sub.as_str()), ("cmd:teams", "In clipboard: “Tên An” · 5 lines"));
        assert!(copied(&i).0.starts_with("<table"));
        assert_eq!((i.actions)().len(), 2);
        assert_eq!(item(&q, 0, From::Clipboard("một dòng".into())).sub, "In clipboard: “một dòng”");
    }
    #[test]
    fn without_text_it_says_so_and_leaves_the_clipboard_alone() {
        for f in [From::Nothing, From::Held] {
            let i = item(&Query::new("teams"), 0, f);
            let mut c = Cx::default();
            ((i.actions)()[0].run)(&mut c);
            assert!(matches!(&c.ops[0], Op::Toast(s) if *s == i.sub));
            assert!(!c.ops.iter().any(|o| matches!(o, Op::Copy(_) | Op::Paste(_))));
        }
    }
}
