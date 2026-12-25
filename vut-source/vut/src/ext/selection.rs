//! Việc làm được với text đang bôi đen ở ứng dụng khác. Chỉ hiện khi ô tìm kiếm còn trống.
//! Khoá `sel:` luôn đứng đầu danh sách (xem `App::root`). Phép tính nằm ở `calculator.rs`.
use super::{web::{as_url, encode}, *};
use crate::win::shell;
use vut_core::selection::{is_vietnamese, snippet};

pub struct Selection(pub Sh);

/// Link dài hơn mức này có thể bị Windows hoặc trình duyệt từ chối.
const URL_MAX: usize = 2000;
const TRANSLATE: &str = "https://translate.google.com/?sl=auto&tl=%t&text=%s&op=translate";

fn translate_url(tpl: &str, to: &str, text: &str) -> String {
    tpl.replace("%t", to).replace("%s", &encode(text))
}

impl Selection {
    fn translate(&self, text: &str) -> Item {
        let tpl = self.0.config.borrow().get("translate_url", TRANSLATE).to_string();
        let vi = is_vietnamese(text);
        let long = translate_url(&tpl, "vi", text).len() > URL_MAX;
        let sub = if long { tr("Long text: copied for you, press Ctrl+V on the page").into() } else { format!("“{}”", snippet(text, 90)) };
        let text = text.to_string();
        let to = move |code: &'static str, label: &'static str| {
            let (tpl, text) = (tpl.clone(), text.clone());
            act(label, move |c| {
                shell::open(&translate_url(&tpl, code, if long { "" } else { &text }));
                if long { c.copy(text.clone()); }
                c.hide();
            })
        };
        let title = if vi { tr("Translate to English") } else { tr("Translate to Vietnamese") };
        Item::new("sel:translate", Icon::Glyph(Glyph::Swap, Hue::Tim), title, move || {
            let mut v = vec![to("vi", tr("Translate to Vietnamese")), to("en", tr("Translate to English"))];
            if vi { v.reverse(); }
            v
        }).sub(sub)
    }
}

impl Extension for Selection {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let sel = self.0.selection.borrow();
        let Some(text) = sel.as_deref().filter(|_| q.empty()) else { return vec![] };
        let mut out = vec![];
        if let Some(u) = as_url(text) {
            out.push(Item::new("sel:url", Icon::Glyph(Glyph::Link, Hue::Bien), tr("Open link"), move || {
                let u = u.clone();
                vec![act(tr("Open in browser"), move |c| { shell::open(&u); c.hide(); })]
            }).sub(snippet(text, 90)));
        } else {
            out.push(self.translate(text));
        }
        let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let url = web::search_url(&self.0, &one_line);
        if url.len() <= URL_MAX && self.0.on(WEB) {
            out.push(Item::new("sel:web", Icon::Glyph(Glyph::Web, Hue::Bien), tr("Search the web"), move || {
                let u = url.clone();
                vec![act(tr("Open in browser"), move |c| { shell::open(&u); c.hide(); })]
            }).sub(format!("“{}”", snippet(text, 90))));
        }
        let body = format!("{text}\n");
        if self.0.on(NOTES) {
            out.push(Item::new("sel:note", Icon::Glyph(Glyph::Plus, Hue::Tim), tr("Create note from selection"), move || {
                let b = body.clone();
                vec![act(tr("Create"), move |c| { c.op(Op::Note(None, b.clone())); })]
            }));
        }
        out.into_iter().map(|i| i.section(tr("Selected text"))).collect()
    }
}
