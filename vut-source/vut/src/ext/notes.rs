//! Ghi chú: danh sách ở đây, soạn thảo trong cửa sổ nổi (`ui/notewin.rs`).
use super::*;
use crate::win::{day_section, shell, time_label};
use vut_core::notes::{self, Note};

pub struct Notes { sh: Sh, cache: Option<Vec<Note>> }
impl Notes {
    pub fn new(sh: Sh) -> Notes { Notes { sh, cache: None } }
    fn notes(&mut self) -> &[Note] {
        let d = self.sh.notes_dir();
        self.cache.get_or_insert_with(|| notes::list(&d))
    }
    fn item(sh: &Sh, n: &Note) -> Item {
        let (sh, path, body) = (sh.clone(), n.path.clone(), n.body.clone());
        let key = format!("note:{}", path.display());
        let pinned = sh.usage.borrow().get(&key).2;
        let k = key.clone();
        let mut i = Item::new(key, Icon::Glyph(Glyph::Note, Hue::Tim), n.title.clone(), move || {
            let (p1, p2, p3) = (path.clone(), path.clone(), path.clone());
            let (b, k, s, s2) = (body.clone(), k.clone(), sh.clone(), sh.clone());
            let title = notes::title_of(&body);
            vec![
                act(tr("Edit note"), move |c| { c.op(Op::Note(Some(p1.clone()), String::new())); }),
                act(tr("Copy contents"), move |c| { c.copy(b.clone()).hide(); }),
                act(tr("New note"), |c| { c.op(Op::Note(None, String::new())); }).key(ctrl('N')),
                act(if pinned { tr("Unpin") } else { tr("Pin") }, move |c| { s.usage.borrow_mut().toggle_pin(&k); c.refresh(); }).key(ctrl('P')),
                act(tr("Show in Explorer"), move |c| { shell::reveal(&p2.to_string_lossy()); c.hide(); }).key(ctrl_shift('E')),
                act(tr("Move to Recycle Bin"), move |c| {
                    let (p, _s) = (p3.clone(), s2.clone());
                    c.op(Op::Confirm(tf("Move “{}” to the Recycle Bin?", &[&title]), tr("Move to Recycle Bin").into(), Rc::new(move |c| {
                        crate::ui::notewin::forget(&p);
                        c.toast(if shell::recycle(&p) { tr("Moved to Recycle Bin") } else { tr("Couldn't delete this file") }).refresh();
                    })));
                }).key(CTRL_DEL).danger(),
            ]
        });
        i.pinned = pinned;
        i
    }
    fn create(text: &str) -> Item {
        let t = text.trim().to_string();
        let title = if t.is_empty() { tr("New note").into() } else { tf("Create note “{}”", &[&t]) };
        Item::new("cmd:note-new", Icon::Glyph(Glyph::Plus, Hue::Tim), title, move || {
            let t = t.clone();
            vec![act(tr("Create"), move |c| { c.op(Op::Note(None, if t.is_empty() { String::new() } else { format!("{t}\n") })); })]
        })
    }
}

impl Extension for Notes {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let mut v = vec![];
        if let Some(s) = q.both("New note") {
            v.push(Self::create("").tag(tr("Notes")).section(tr("Commands")).score(s));
        }
        if let Some(s) = [q.both("All notes"), q.both("Notes"), q.score("danh sach ghi chu")].into_iter().flatten().max() {
            v.push(Item::new("cmd:notes", Icon::Glyph(Glyph::Note, Hue::Tim), tr("All notes"), || vec![act(tr("Open"), |c| { c.op(Op::Tab(Tab::Notes)).op(Op::Query(String::new())); })])
                .sub(tr("View, search and edit your notes")).tag(tr("Notes")).section(tr("Commands")).score(s));
        }
        if q.folded.trim().chars().count() >= 2 {
            let sh = self.sh.clone();
            v.extend(self.notes().iter().filter_map(|n| Some(Self::item(&sh, n).tag(tr("Notes")).section(tr("Notes")).score(q.score(&n.title).filter(|s| *s > 280)? - 30))).take(5));
            let mut c = Self::create(q.raw).section(tr("Use this search to")).score(-101);
            c.key = "note:from-query".into();
            v.push(c);
        }
        v
    }
    fn find(&mut self, key: &str) -> Option<Item> {
        let Some(p) = key.strip_prefix("note:") else {
            return key.starts_with("cmd:").then(|| self.root(&Query::any()).into_iter().find(|i| i.key == key)).flatten();
        };
        let sh = self.sh.clone();
        self.notes().iter().find(|n| n.path.to_string_lossy() == p).map(|n| Self::item(&sh, n).tag(tr("Notes")).section(tr("Notes")))
    }
    fn tab(&self) -> Option<Tab> { Some(Tab::Notes) }
    fn placeholder(&self) -> &'static str { tr("Search notes, or type a title to create one") }
    fn split(&self) -> bool { true }
    fn empty(&self) -> (&'static str, &'static str) { (tr("No notes yet"), tr("Press Enter to create the first one")) }
    fn list(&mut self, q: &Query) -> Vec<Item> {
        let sh = self.sh.clone();
        let needle = q.folded.trim().to_string();
        let mut v: Vec<Item> = self.notes().iter()
            .filter(|n| needle.is_empty() || { let b = search::fold(&n.body); needle.split_whitespace().all(|w| b.contains(w)) })
            .map(|n| { let i = Self::item(&sh, n); let s = if i.pinned { tr("Pinned") } else { day_section(n.modified / 1000) }; i.section(s) })
            .collect();
        v.sort_by_key(|i| !i.pinned);
        let c = Self::create(q.raw);
        if needle.is_empty() { v.insert(0, c) } else { v.push(c.section(tr("Create new"))) }
        v
    }
    fn detail(&mut self, key: &str) -> Option<Detail> {
        let p = key.strip_prefix("note:")?.to_string();
        let n = self.notes().iter().find(|n| n.path.to_string_lossy() == p)?;
        Some(Detail {
            preview: Preview::Text(n.body.chars().take(4000).collect()),
            meta: vec![(tr("Edited"), time_label(n.modified / 1000)), (tr("File"), n.path.file_name()?.to_string_lossy().into_owned())],
        })
    }
    fn on_hide(&mut self) { self.cache = None; }
}
