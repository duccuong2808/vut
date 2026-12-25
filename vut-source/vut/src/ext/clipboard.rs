//! Lịch sử clipboard.
use super::*;
use crate::win::{clip, day_section, shell, time_label};
use vut_core::store::{Entry, Kind};

#[derive(Clone, Copy, PartialEq)]
enum Filter { All, Text, Link, Image, Files }

pub struct Clipboard { sh: Sh, filter: Filter }
impl Clipboard {
    pub fn new(sh: Sh) -> Clipboard { Clipboard { sh, filter: Filter::All } }
}

fn color(t: &str) -> Option<u32> {
    let h = t.trim().strip_prefix('#')?;
    match h.len() {
        6 => u32::from_str_radix(h, 16).ok(),
        3 => u32::from_str_radix(&h.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        _ => None,
    }
}
fn is_link(e: &Entry) -> bool {
    e.kind == Kind::Text && e.text.len() < 2000 && e.text.trim().starts_with("http") && super::web::as_url(&e.text).is_some()
}
fn looks_like_code(t: &str) -> bool {
    let n = t.chars().take(2000).filter(|c| "{}();=<>[]|\\$`".contains(*c)).count();
    n * 25 > t.chars().take(2000).count() || t.lines().take(40).filter(|l| l.starts_with("  ") || l.starts_with('\t')).count() > 2
}
fn title(e: &Entry) -> String {
    match e.kind {
        Kind::Text => e.text.trim_start().chars().take(160).collect(),
        Kind::Image { w, h } => tf("Image {} × {}", &[&w, &h]),
        Kind::Files => {
            let mut it = e.text.lines();
            let first = it.next().unwrap_or("").trim_end_matches('\\').rsplit('\\').next().unwrap_or("").to_string();
            match it.count() { 0 => first, n => tf("{} and {} more", &[&first, &n]) }
        }
    }
}

fn payload(sh: &Sh, id: u64, plain: bool) -> Option<Clip> {
    let s = sh.store.borrow();
    let e = s.get(id)?;
    Some(match e.kind {
        Kind::Text => Clip::Text(s.full_text(e)),
        Kind::Image { .. } => Clip::Png(s.blobs().read(id)?),
        Kind::Files if plain => Clip::Text(e.text.clone()),
        Kind::Files => {
            let f = clip::existing(&e.text.lines().map(String::from).collect::<Vec<_>>());
            if f.is_empty() { return None }
            Clip::Files(f)
        }
    })
}

fn actions(sh: &Sh, id: u64) -> Vec<Action> {
    let Some(e) = sh.store.borrow().get(id).cloned() else { return vec![] };
    let send = |label: &str, paste: bool, plain: bool| {
        let sh = sh.clone();
        act(label, move |c| match payload(&sh, id, plain) {
            Some(p) if paste => { touch(&sh, id); c.op(Op::Paste(p)); }
            Some(p) => { touch(&sh, id); c.op(Op::Copy(p)).hide(); }
            None => { c.toast(tr("The original content is gone")); }
        })
    };
    let mut v = vec![send(tr("Paste"), true, false), send(tr("Copy"), false, false)];
    if e.kind == Kind::Files {
        v.push(send(tr("Paste as path"), true, true).key(ctrl_shift('V')));
        let p = e.text.lines().next().unwrap_or("").to_string();
        v.push(act(tr("Show in Explorer"), move |c| { shell::reveal(&p); c.hide(); }).key(ctrl_shift('E')));
    }
    if is_link(&e) {
        let u = e.text.trim().to_string();
        v.push(act(tr("Open link"), move |c| { shell::open(&u); c.hide(); }).key(ctrl('O')));
    }
    if e.kind == Kind::Text && sh.on(NOTES) {
        let sh = sh.clone();
        v.push(act(tr("Save as note"), move |c| {
            if let Some(Clip::Text(t)) = payload(&sh, id, true) { c.op(Op::Note(None, t)); }
        }).key(ctrl_shift('N')));
    }
    let s = sh.clone();
    let pinned = e.pinned;
    v.push(act(if pinned { tr("Unpin") } else { tr("Pin") }, move |c| { s.store.borrow_mut().pin(id, !pinned); c.refresh(); }).key(ctrl('P')));
    let s = sh.clone();
    v.push(act(tr("Delete item"), move |c| { s.store.borrow_mut().delete(id); c.refresh(); }).key(CTRL_DEL).danger());
    let s = sh.clone();
    v.push(act(tr("Clear all history"), move |c| {
        let s = s.clone();
        c.op(Op::Confirm(tr("Clear all history? Pinned items are kept.").into(), tr("Clear all").into(), Rc::new(move |c| {
            s.store.borrow_mut().clear();
            c.toast(tr("History cleared")).refresh();
        })));
    }).danger());
    v
}
fn touch(sh: &Sh, id: u64) {
    sh.store.borrow_mut().touch(id, crate::win::now());
}

impl Extension for Clipboard {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        q.both("Clipboard history").map(|s| {
            Item::new("cmd:clip", Icon::Glyph(Glyph::Clip, Hue::Bien), tr("Clipboard history"), || vec![act(tr("Open"), |c| { c.op(Op::Tab(Tab::Clip)).op(Op::Query(String::new())); })])
                .tag(tr("Clipboard")).section(tr("Commands")).score(s)
        }).into_iter().collect()
    }
    fn tab(&self) -> Option<Tab> { Some(Tab::Clip) }
    fn placeholder(&self) -> &'static str { tr("Search what you've copied") }
    fn split(&self) -> bool { true }
    fn empty(&self) -> (&'static str, &'static str) {
        if self.sh.config.borrow().flag("clip_paused", false) { (tr("Recording is paused"), tr("Turn it back on with “Resume clipboard recording”")) } else { (tr("Nothing here yet"), tr("Copy text, images or files and they show up here")) }
    }
    fn filter(&self) -> Option<&'static str> {
        Some(match self.filter { Filter::All => tr("All types"), Filter::Text => tr("Text"), Filter::Link => tr("Links"), Filter::Image => tr("Images"), Filter::Files => tr("Files") })
    }
    fn next_filter(&mut self) {
        self.filter = match self.filter { Filter::All => Filter::Text, Filter::Text => Filter::Link, Filter::Link => Filter::Image, Filter::Image => Filter::Files, Filter::Files => Filter::All };
    }
    fn on_hide(&mut self) { self.filter = Filter::All; }

    fn list(&mut self, q: &Query) -> Vec<Item> {
        let store = self.sh.store.borrow();
        let f = self.filter;
        let needle = q.folded.trim();
        let mut v: Vec<Item> = store.entries.iter().rev()
            .filter(|e| match f {
                Filter::All => true,
                Filter::Text => e.kind == Kind::Text && !is_link(e),
                Filter::Link => is_link(e),
                Filter::Image => matches!(e.kind, Kind::Image { .. }),
                Filter::Files => e.kind == Kind::Files,
            })
            .filter(|e| needle.is_empty() || {
                let t = search::fold(&e.text);
                let kind = if let Kind::Image { .. } = e.kind { "anh image" } else { "" };
                needle.split_whitespace().all(|w| t.contains(w) || kind.contains(w) || search::fold(&e.source).contains(w))
            })
            .map(|e| {
                let icon = match e.kind {
                    Kind::Text => match color(&e.text) {
                        Some(c) => Icon::Color(c),
                        None if is_link(e) => Icon::Glyph(Glyph::Link, Hue::Bien),
                        None => Icon::Glyph(Glyph::Text, Hue::Da),
                    },
                    Kind::Image { .. } => Icon::Glyph(Glyph::Image, Hue::La),
                    Kind::Files => Icon::Glyph(Glyph::File, Hue::Nghe),
                };
                let (sh, id) = (self.sh.clone(), e.id);
                let mut i = Item::new(id.to_string(), icon, title(e), move || actions(&sh, id)).section(if e.pinned { tr("Pinned") } else { day_section(e.time) });
                i.pinned = e.pinned;
                i
            }).collect();
        v.sort_by_key(|i| !i.pinned);
        v
    }
    fn detail(&mut self, key: &str) -> Option<Detail> {
        let s = self.sh.store.borrow();
        let e = s.get(key.parse().ok()?)?;
        let mut meta = vec![];
        if !e.source.is_empty() {
            meta.push((tr("From"), e.source.trim_end_matches(".exe").trim_end_matches(".EXE").to_string()));
        }
        meta.push((tr("Copied"), time_label(e.time)));
        let preview = match e.kind {
            Kind::Text => {
                let t: String = e.text.chars().take(4000).collect();
                let n = if e.blob { tf("{} (showing the start)", &[&size_label(e.size)]) } else { tf("{} characters · {} lines", &[&e.text.chars().count(), &e.text.lines().count()]) };
                meta.push((tr("Length"), n));
                if let Some(c) = color(&t) {
                    meta.push(("RGB", format!("{}, {}, {}", c >> 16, c >> 8 & 255, c & 255)));
                    Preview::Color(c)
                } else if looks_like_code(&t) { Preview::Code(t) } else { Preview::Text(t) }
            }
            Kind::Image { w, h } => {
                meta.push((tr("Size"), format!("{w} × {h} · {}", size_label(e.size))));
                Preview::Blob(e.id)
            }
            Kind::Files => {
                meta.push((tr("Items"), e.text.lines().count().to_string()));
                Preview::Code(e.text.clone())
            }
        };
        Some(Detail { preview, meta })
    }
}
