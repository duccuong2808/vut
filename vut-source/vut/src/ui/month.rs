//! Vẽ lịch tháng: lưới ngày bên trái, chi tiết ngày đang chọn bên phải.
use super::{paint::{Al, Font, Painter, R}, theme::{Rgba, Theme}};
use crate::ext::{tr, DayCell, DayInfo, Go, Month};
use vut_core::i18n::mark;

const SIDE: f32 = 256.0;
const GAP: f32 = 14.0;
const TITLE: f32 = 36.0;
const WEEK: f32 = 22.0;
const WEEKDAYS: [&str; 7] = [mark("Mon"), mark("Tue"), mark("Wed"), mark("Thu"), mark("Fri"), mark("Sat"), mark("Sun")];

/// Vẽ vào khung `r`, trả về các vùng bấm được.
pub fn draw(p: &Painter, t: &Theme, m: &Month, r: R, hover: Option<Go>) -> Vec<(R, Go)> {
    let mut hits = vec![];
    let g = R::new(r.x, r.y, r.w - SIDE - GAP, r.h);
    head(p, t, m, g, hover, &mut hits);
    let (cw, ch) = (g.w / 7.0, (g.h - TITLE - WEEK) / 6.0);
    for (i, d) in WEEKDAYS.into_iter().enumerate() {
        p.text(tr(d), R::new(g.x + cw * i as f32, g.y + TITLE, cw, WEEK), Font::Label, if i == 6 { t.danger } else { t.faint }, Al::C);
    }
    for (i, d) in m.days.iter().enumerate() {
        let c = R::new(g.x + cw * (i % 7) as f32, g.y + TITLE + WEEK + ch * (i / 7) as f32, cw, ch);
        cell(p, t, d, c.inset(2.0, 2.0), hover == Some(Go::Day(d.j)));
        hits.push((c, Go::Day(d.j)));
    }
    side(p, t, &m.info, R::new(g.right() + GAP, r.y, SIDE, r.h - 4.0), hover, &mut hits);
    hits
}

/// Tên tháng, nút lùi, tiến và về hôm nay.
fn head(p: &Painter, t: &Theme, m: &Month, g: R, hover: Option<Go>, hits: &mut Vec<(R, Go)>) {
    let tw = p.measure(&m.title, Font::Mid);
    p.text(&m.title, R::new(g.x + 10.0, g.y, tw + 2.0, 32.0), Font::Mid, t.text, Al::L);
    let mut x = g.right();
    for (label, to) in [("›", Go::Months(1)), (tr("Today"), Go::Today), ("‹", Go::Months(-1))] {
        let (font, w) = if to == Go::Today { (Font::Small, p.measure(label, Font::Small) + 22.0) } else { (Font::Mid, 32.0) };
        let b = R::new(x - w, g.y + 2.0, w, 28.0);
        p.fill(b, 14.0, t.text, if hover == Some(to) { 0.12 } else { 0.05 });
        // Dấu ‹ › nằm thấp hơn giữa dòng chữ
        p.text(label, if to == Go::Today { b } else { R::new(b.x, b.y - 2.0, b.w, b.h) }, font, if hover == Some(to) { t.text } else { t.dim }, Al::C);
        hits.push((b, to));
        x = b.x - 6.0;
    }
    p.text(&m.sub, R::new(g.x + tw + 22.0, g.y + 2.0, x - g.x - tw - 26.0, 32.0), Font::Small, t.faint, Al::L);
}

fn cell(p: &Painter, t: &Theme, d: &DayCell, c: R, hover: bool) {
    if d.sel {
        p.fill(c, 10.0, t.accent, if t.light { 0.24 } else { 0.22 });
        p.stroke(c, 10.0, Rgba(t.accent, 0.65));
    } else if hover {
        p.fill(c, 10.0, t.text, 0.06);
    }
    let num = R::new(c.x + c.w / 2.0 - 15.0, c.y + 3.0, 30.0, 24.0);
    if d.today {
        p.fill(num, 12.0, t.accent, 1.0);
    }
    let sun = match () { _ if d.today => t.on_accent, _ if !d.inside => t.faint, _ if d.sunday => t.danger, _ => t.text };
    p.text(&d.sun.to_string(), num, Font::Title, sun, Al::C);
    let moon = if d.inside && (d.strong || d.holiday) { t.accent_text() } else { t.faint };
    let tw = p.measure(&d.moon, Font::Small);
    let m = R::new(c.x, num.bottom(), c.w, c.bottom() - num.bottom() - 2.0);
    p.text(&d.moon, m, Font::Small, moon, Al::C);
    if d.holiday {
        p.fill(R::new(c.x + (c.w + tw) / 2.0 + 4.0, m.y + m.h / 2.0 - 1.5, 5.0, 5.0), 2.5, if d.inside { t.danger } else { t.faint }, 1.0);
    }
}

fn side(p: &Painter, t: &Theme, i: &DayInfo, r: R, hover: Option<Go>, hits: &mut Vec<(R, Go)>) {
    if t.glass { p.glass(r, 16.0, t.card, if t.light { 0.34 } else { 0.05 }, t.light); } else { p.fill(r, 16.0, t.card, 1.0); }
    p.stroke(r, 16.0, t.line);
    let (x, w) = (r.x + 16.0, r.w - 32.0);
    p.text(&i.date, R::new(x, r.y + 10.0, w, 20.0), Font::Small, t.dim, Al::L);
    let tw = p.measure(&i.moon, Font::Big);
    p.text(&i.moon, R::new(x, r.y + 28.0, w, 44.0), Font::Big, t.text, Al::L);
    p.text(tr("lunar"), R::new(x + tw + 8.0, r.y + 38.0, w - tw - 8.0, 32.0), Font::Body, t.dim, Al::L);
    let mut y = r.y + 74.0;
    if !i.holidays.is_empty() {
        p.text(&i.holidays.join(" · "), R::new(x, y, w, 20.0), Font::Label, t.accent_text(), Al::L);
        y += 20.0;
    }
    for l in &i.lines {
        p.text(l, R::new(x, y, w, 19.0), Font::Small, t.dim, Al::L);
        y += 19.0;
    }
    p.fill(R::new(x, y + 9.0, w, 1.0), 0.0, t.line.0, t.line.1);
    p.text(tr("Coming up"), R::new(x, y + 16.0, w, 20.0), Font::Label, t.faint, Al::L);
    y += 38.0;
    for (j, name, when) in &i.next {
        let b = R::new(x - 6.0, y, w + 12.0, 22.0);
        if b.bottom() > r.bottom() - 4.0 {
            break; // chỉ hiện vừa đủ chỗ
        }
        if hover == Some(Go::Day(*j)) {
            p.fill(b, 7.0, t.text, 0.06);
        }
        let tw = p.measure(when, Font::Small);
        p.text(name, R::new(x, y, w - tw - 8.0, 22.0), Font::Small, t.text, Al::L);
        p.text(when, R::new(x + w - tw, y, tw + 1.0, 22.0), Font::Small, t.faint, Al::R);
        hits.push((b, Go::Day(*j)));
        y += 22.0;
    }
}
