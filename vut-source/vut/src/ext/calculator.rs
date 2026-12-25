//! Tính toán và chuyển đổi.
use super::*;
use vut_core::calc::{self, Answer, Ctx, Outcome};

pub struct Calculator {
    sh: Sh,
    /// (biểu thức, kết quả hiển thị, giá trị copy) — mới nhất ở cuối.
    hist: Rc<RefCell<Vec<[String; 3]>>>,
}
const KEEP: usize = 50;

impl Calculator {
    pub fn new(sh: Sh) -> Calculator {
        let hist = std::fs::read_to_string(sh.data.join("calc.tsv")).unwrap_or_default().lines().filter_map(|l| {
            let v: Vec<_> = l.split('\t').map(String::from).collect();
            v.try_into().ok()
        }).collect();
        Calculator { sh, hist: Rc::new(RefCell::new(hist)) }
    }
    fn eval(&self, q: &str) -> Outcome {
        calc::eval(q, &Ctx { rates: &self.sh.rates.borrow(), comma_decimal: self.sh.comma() })
    }
    fn date(&self, q: &Query) -> Option<Answer> {
        vut_core::dates::eval(q.raw, &lunar::clock(&self.sh))
    }
    fn hero(&self, q: &Query) -> Option<Item> {
        if let Some(a) = self.date(q) {
            let hero = Hero { expr: a.expr.clone(), result: a.display.clone(), note: a.note.clone() };
            let g = if a.note.contains("UTC") { Glyph::Clock } else { Glyph::Calendar };
            let mut i = self.item("calc:now".into(), Icon::Glyph(g, Hue::Bien), a);
            i.hero = Some(hero);
            return Some(i.score(3000).section(""));
        }
        match self.eval(q.raw) {
            Outcome::Answer(a) => {
                let note = a.note.clone();
                let hero = Hero { expr: a.expr.clone(), result: a.display.clone(), note };
                let mut i = self.item("calc:now".into(), Icon::Glyph(Glyph::Calc, Hue::Nghe), a);
                i.hero = Some(hero);
                Some(i.score(3000).section(""))
            }
            Outcome::NeedRates => {
                let busy = self.sh.rates_busy.get();
                let (t, s) = if busy { (tr("Loading exchange rates…"), "") } else { (tr("No exchange rates yet"), tr("The first download needs a connection")) };
                Some(Item::new("calc:rates", Icon::Glyph(Glyph::Swap, Hue::Nghe), t, || vec![act(tr("Load rates"), |c| { c.op(Op::FetchRates); })]).sub(s).score(3000))
            }
            Outcome::None => None,
        }
    }
    /// Kết quả của phép tính đang bôi đen ở ứng dụng khác. Thiếu tỷ giá thì thôi, không tự tải.
    fn selected(&self) -> Option<Item> {
        let sel = self.sh.selection.borrow();
        let s = sel.as_deref().filter(|s| vut_core::selection::maybe_math(s))?;
        let Outcome::Answer(a) = self.eval(s) else { return None };
        let hero = Hero { expr: a.expr.clone(), result: a.display.clone(), note: a.note.clone() };
        let mut i = self.item("sel:calc".into(), Icon::Glyph(Glyph::Calc, Hue::Nghe), a);
        i.hero = Some(hero);
        Some(i.section(tr("Selected text")))
    }
    fn item(&self, key: String, icon: Icon, a: Answer) -> Item {
        let (hist, path) = (self.hist.clone(), self.sh.data.join("calc.tsv"));
        Item::new(key, icon, a.display.clone(), move || {
            let save = {
                let (hist, path, a) = (hist.clone(), path.clone(), a.clone());
                move || {
                    let mut h = hist.borrow_mut();
                    let row = [a.expr.clone(), a.display.clone(), a.raw.clone()].map(|s| s.replace(['\t', '\n'], " "));
                    h.retain(|r| *r != row);
                    h.push(row);
                    let extra = h.len().saturating_sub(KEEP);
                    h.drain(..extra);
                    let s: String = h.iter().map(|r| r.join("\t") + "\n").collect();
                    let _ = write_atomic(&path, s.as_bytes());
                }
            };
            let (s1, s2) = (save.clone(), save);
            let (r1, r2, r3) = (a.raw.clone(), a.raw.clone(), a.raw.clone());
            let d = a.display.clone();
            vec![
                act(tr("Copy result"), move |c| { s1(); c.copy(r1.clone()).hide(); }),
                act(tr("Paste into app"), move |c| { s2(); c.op(Op::Paste(Clip::Text(r2.clone()))); }),
                act(tr("Copy as shown"), move |c| { c.copy(d.clone()).hide(); }).key(ctrl_shift('C')),
                act(tr("Continue with result"), move |c| { c.op(Op::Query(r3.clone())); }).key(ctrl('E')),
            ]
        })
    }
}

impl Extension for Calculator {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        // Đúng tên lệnh "lịch âm": nhường cho lệnh mở lịch, dòng đó đã ghi ngày âm hôm nay
        if self.sh.on(LUNAR) && q.folded.trim() == "lich am" {
            return vec![];
        }
        if q.empty() { self.selected() } else { self.hero(q) }.into_iter().collect()
    }
    fn tab(&self) -> Option<Tab> { Some(Tab::Calc) }
    fn placeholder(&self) -> &'static str { tr("15% of 80  ·  10 km to mi  ·  100 usd to eur  ·  255 to hex") }
    fn empty(&self) -> (&'static str, &'static str) {
        (tr("Type a calculation or an amount"), tr("Try (120+80)*3   ·   5ft 11in to cm   ·   500k vnd to usd"))
    }
    fn list(&mut self, q: &Query) -> Vec<Item> {
        if !q.empty() {
            let mut out: Vec<Item> = self.hero(q).into_iter().collect();
            if self.date(q).is_some() {
                return out;
            }
            let all = calc::expand(q.raw, &Ctx { rates: &self.sh.rates.borrow(), comma_decimal: self.sh.comma() });
            let shown = out.first().and_then(|i| i.hero.as_ref()).map(|h| h.result.clone());
            out.extend(all.into_iter().filter(|a| Some(&a.display) != shown.as_ref()).enumerate()
                .map(|(i, a)| self.item(format!("calc:{i}"), Icon::Glyph(Glyph::Swap, Hue::La), a).section(tr("Other units"))));
            return out;
        }
        self.hist.borrow().iter().rev().enumerate().map(|(i, [e, d, r])| {
            let a = Answer { expr: e.clone(), display: d.clone(), raw: r.clone(), note: String::new() };
            self.item(format!("hist:{i}"), Icon::Glyph(Glyph::Calc, Hue::Nghe), a).sub(e.clone()).section(tr("Recent"))
        }).collect()
    }
}
