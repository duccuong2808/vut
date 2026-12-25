//! Lịch âm: lịch tháng, đổi ngày hai chiều, ngày lễ sắp tới, chọn loại lịch (Việt Nam, Trung Quốc, Hàn Quốc, Nhật Bản).
//! Loại lịch đã chọn dùng chung cho cả phần ngày giờ của Máy tính.
use super::*;
use vut_core::{dates::{add_months, from_jd, jd, long, lookup, month_title, rel, short, solar_holiday, Now, Ymd}, lunar::{self, Cal, CALS, CONFIG}};

pub struct Lunar {
    sh: Sh,
    /// Ngày đang chọn trên lịch tháng; None = hôm nay.
    day: Option<i64>,
    /// Từ khoá đã đọc lần trước: chỉ nhảy tới ngày đã gõ khi chữ thay đổi, để còn bấm sang ngày khác được.
    typed: String,
    /// Ngày đang chọn đến từ một ngày âm đã gõ, nên kết quả để copy là ngày dương.
    from_lunar: bool,
    /// Đang hiện lịch tháng (không phải danh sách tìm ngày lễ).
    grid: bool,
}
impl Lunar {
    pub fn new(sh: Sh) -> Lunar {
        Lunar { sh, day: None, typed: String::new(), from_lunar: false, grid: true }
    }
}
/// Khoảng ngày xem được trên lịch tháng.
const YEARS: (Ymd, Ymd) = (Ymd::new(2, 1, 1), Ymd::new(9998, 12, 31));

/// Loại lịch đang chọn.
pub fn cal(sh: &Shared) -> Cal {
    Cal::from_key(sh.config.borrow().get(CONFIG, ""))
}
/// Giờ hiện tại kèm loại lịch, để đọc câu hỏi về ngày.
pub fn clock(sh: &Shared) -> Now {
    Now { unix: crate::win::now(), off_min: crate::win::utc_offset_min(), cal: cal(sh) }
}

fn pick(sh: &Sh, to: Cal) -> Action {
    let sh = sh.clone();
    act(tr("Use this calendar"), move |c| {
        sh.config.borrow_mut().set(CONFIG, to.key());
        c.toast(tf("Lunar calendar: {}", &[&tr(to.name())])).refresh();
    })
}
fn copy(result: String, solar: String) -> Vec<Action> {
    let (r, p) = (result.clone(), result);
    vec![
        act(tr("Copy result"), move |c| { c.copy(r.clone()).hide(); }),
        act(tr("Paste into app"), move |c| { c.op(Op::Paste(Clip::Text(p.clone()))); }),
        act(tr("Copy solar date"), move |c| { c.copy(solar.clone()).hide(); }).key(ctrl_shift('C')),
    ]
}

/// Ngày đang chọn, để Enter và bảng thao tác dùng được trên lịch tháng.
fn day_item(j: i64, from_lunar: bool, c: Cal) -> Item {
    let (sun, moon) = (long(j), lunar::label(j, c));
    let title = format!("{sun} · {moon}");
    let (result, s) = (if from_lunar { sun } else { moon }, short(j));
    Item::new("lunar:day", Icon::Glyph(Glyph::Moon, Hue::Tim), title, move || copy(result.clone(), s.clone()))
}

/// Ngày lễ, mùng 1 và rằm sắp tới, gần nhất trước.
fn events(today: i64, c: Cal) -> Vec<(i64, String)> {
    let mut v: Vec<(i64, String)> = lunar::upcoming(today, c).into_iter().map(|(j, n)| (j, tr(n).to_string())).collect();
    for (j, full) in lunar::moon_days(today, c) {
        if !v.iter().any(|x| x.0 == j) {
            let m = lunar::to_lunar(from_jd(j), c);
            let month = format!("{}{}", m.m, if m.leap { tr(" (leap)") } else { "" });
            v.push((j, tf(if full { mark("15th of lunar month {}") } else { mark("1st of lunar month {}") }, &[&month])));
        }
    }
    v.sort();
    v
}
fn event_item(j: i64, name: String, today: i64, c: Cal) -> Item {
    let (d, s) = (long(j), short(j));
    let sub = format!("{} · {} {}", long(j), lunar::day_month(lunar::to_lunar(from_jd(j), c)), tr("lunar"));
    Item::new(format!("lunar:{j}:{name}"), Icon::Glyph(Glyph::Calendar, Hue::Nghe), name, move || {
        let s2 = s.clone();
        let mut a = vec![act(tr("Show in calendar"), move |c| { c.op(Op::Query(s2.clone())); })];
        a.extend(copy(d.clone(), s.clone()));
        a
    }).sub(sub).tag(rel(j - today)).section(tr("Coming up"))
}

/// Ngày lễ của ngày j. Lễ dương lịch chỉ có danh sách cho Việt Nam.
fn holidays(j: i64, c: Cal) -> Vec<&'static str> {
    lunar::festival_on(j, c).into_iter().chain(solar_holiday(j).filter(|_| c == Cal::Vn)).map(tr).collect()
}

/// Lưới 6 tuần của tháng chứa ngày `sel`.
fn month(sel: i64, today: i64, c: Cal) -> Month {
    let t = from_jd(sel);
    let first = jd(Ymd::new(t.y, t.m, 1));
    let start = first - first.rem_euclid(7);
    let last = add_months(first, 1) - 1;
    let moon = |j| lunar::to_lunar(from_jd(j), c);
    let days = (start..start + 42).map(|j| {
        let l = moon(j);
        DayCell {
            j,
            sun: from_jd(j).d,
            moon: if l.d == 1 { lunar::day_month(l) } else { l.d.to_string() },
            inside: (first..=last).contains(&j),
            today: j == today,
            sel: j == sel,
            sunday: j.rem_euclid(7) == 6,
            strong: l.d == 1 || l.d == 15,
            holiday: !holidays(j, c).is_empty(),
        }
    }).collect();
    let l = moon(sel);
    let info = DayInfo {
        date: long(sel),
        moon: lunar::day_month(l),
        lines: vec![
            lunar::year_animal(l.y, c),
            format!("{} · {}", tf("Day {}", &[&lunar::day_name(sel, c)]), lunar::term_label(lunar::term_at(sel + 1, c))),
            rel(sel - today),
        ],
        holidays: holidays(sel, c),
        next: events(today, c).into_iter().filter(|e| e.0 > today).take(8).map(|(j, n)| (j, n, rel(j - today))).collect(),
    };
    Month {
        title: month_title(t.y, t.m),
        sub: format!("{} – {} {}", lunar::day_month(moon(first)), lunar::day_month(moon(last)), tr("lunar")),
        days,
        info,
    }
}

impl Extension for Lunar {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        if q.empty() {
            return vec![];
        }
        let (now, mut v) = (clock(&self.sh), vec![]);
        if let Some(s) = q.both("Lunar calendar").or_else(|| q.score("am lich lich van nien chinese calendar lich thang month").map(|s| s - 50)) {
            v.push(Item::new("cmd:lunar", Icon::Glyph(Glyph::Calendar, Hue::Tim), tr("Lunar calendar"), || vec![act(tr("Open"), |c| { c.op(Op::Tab(Tab::Lunar)).op(Op::Query(String::new())); })])
                .sub(lunar::label(now.today(), now.cal)).tag(tr(now.cal.name())).section(tr("Commands")).score(s));
        }
        // Đổi loại lịch: "lịch âm", "lịch trung quốc", "lunar korea"
        let asked = q.any || (q.folded.contains("lich") || q.folded.contains("lunar")) && q.folded.split_whitespace().count() >= 2;
        for (c, key, name) in CALS.into_iter().filter(|_| asked) {
            let s = every("Lunar calendar: {}").zip(every(name)).filter_map(|(t, n)| q.score(&t.replace("{}", n))).max();
            let Some(s) = s else { continue };
            let sh = self.sh.clone();
            v.push(Item::new(format!("cmd:lunar-{key}"), Icon::Glyph(Glyph::Moon, Hue::Da), tf("Lunar calendar: {}", &[&tr(name)]), move || vec![pick(&sh, c)])
                .tag(if c == now.cal { tr("In use") } else { "" }).section(tr("Commands")).score(s - 60));
        }
        v
    }
    fn tab(&self) -> Option<Tab> { Some(Tab::Lunar) }
    fn placeholder(&self) -> &'static str { tr("Type a date: 25/12, 15/8 lunar, mid autumn") }
    fn filter(&self) -> Option<&'static str> { Some(tr(cal(&self.sh).name())) }
    fn next_filter(&mut self) {
        let c = cal(&self.sh).next();
        self.sh.config.borrow_mut().set(CONFIG, c.key());
        self.typed.clear(); // "1/1 âm" ở lịch khác có thể là ngày khác: đọc lại
    }
    fn list(&mut self, q: &Query) -> Vec<Item> {
        let now = clock(&self.sh);
        let today = now.today();
        self.grid = true;
        if self.typed != q.raw {
            if let Some((j, l)) = lookup(q.raw, &now) {
                (self.day, self.from_lunar) = (Some(j), l);
            } else if !q.empty() && !q.raw.contains(|c: char| c.is_ascii_digit()) {
                // Không phải ngày: tìm theo tên ngày lễ. Có chữ số thì là ngày đang gõ dở, giữ nguyên lịch
                self.grid = false;
                let mut v: Vec<Item> = events(today, now.cal).into_iter()
                    .filter_map(|(j, n)| { let s = q.score(&n).filter(|s| *s > 280)?; Some(event_item(j, n, today, now.cal).score(s)) }).collect();
                v.sort_by_key(|i| -i.score);
                return v;
            }
            self.typed = q.raw.into();
        }
        vec![day_item(self.day.unwrap_or(today), self.from_lunar, now.cal)]
    }
    fn month(&mut self) -> Option<Month> {
        let now = clock(&self.sh);
        self.grid.then(|| month(self.day.unwrap_or(now.today()), now.today(), now.cal))
    }
    fn go(&mut self, to: Go) {
        let j = self.day.unwrap_or(clock(&self.sh).today());
        self.from_lunar = false;
        self.day = match to {
            Go::Day(j) => Some(j),
            Go::Days(n) => Some(j + n),
            Go::Months(n) => Some(add_months(j, n)),
            Go::Today => None,
        }.map(|j| j.clamp(jd(YEARS.0), jd(YEARS.1)));
    }
    fn on_hide(&mut self) {
        (self.day, self.from_lunar) = (None, false);
        self.typed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> i64 {
        jd(Ymd::new(y, m, d))
    }
    /// (ngày đang chọn, ngày âm của nó) sau khi gõ `q`.
    fn at(e: &mut Lunar, q: &str) -> (Ymd, String) {
        assert_eq!(e.list(&Query::new(q)).len(), 1, "{q}");
        let m = e.month().unwrap();
        (from_jd(m.days.iter().find(|d| d.sel).unwrap().j), m.info.moon)
    }

    #[test]
    fn month_grid() {
        let m = month(day(2026, 12, 25), day(2026, 12, 25), Cal::Vn);
        assert_eq!((m.title.as_str(), m.sub.as_str()), ("December 2026", "23/10 – 23/11 lunar"));
        assert_eq!(m.days.len(), 42);
        // 1/12/2026 là thứ Ba: ô đầu là thứ Hai 30/11
        assert_eq!((from_jd(m.days[0].j), m.days[0].inside, m.days[1].inside), (Ymd::new(2026, 11, 30), false, true));
        assert_eq!(m.days.iter().filter(|d| d.inside).count(), 31);
        assert!(m.days.iter().enumerate().all(|(i, d)| d.sunday == (i % 7 == 6)));
        let cell = |d: u32| m.days.iter().find(|c| c.inside && c.sun == d).unwrap();
        assert!(cell(25).today && cell(25).sel && cell(25).holiday && cell(25).moon == "17");
        // Mùng 1 tháng 11 là 9/12, rằm là 23/12
        assert!(cell(9).strong && cell(9).moon == "1/11" && cell(23).strong && !cell(10).strong);
        assert_eq!((m.info.holidays.as_slice(), m.info.next.len()), (["Christmas"].as_slice(), 8));
        // Tháng bắt đầu đúng thứ Hai, và tháng có Tết
        assert_eq!(month(day(2027, 2, 6), 0, Cal::Vn).days[0].j, day(2027, 2, 1));
        assert_eq!(month(day(2027, 2, 6), 0, Cal::Vn).info.holidays, ["Lunar New Year"]);
        // Lễ dương lịch Việt Nam không hiện ở lịch nước khác
        assert!(month(day(2027, 9, 2), 0, Cal::Cn).info.holidays.is_empty());
    }
    #[test]
    fn moves_between_days_and_months() {
        let sh = super::super::tests::shared("lunar-go");
        let mut e = Lunar::new(sh.clone());
        let today = clock(&sh).today();
        assert_eq!(at(&mut e, "").0, from_jd(today));
        assert_eq!(at(&mut e, "31/1/2027").0, Ymd::new(2027, 1, 31));
        // Chữ vẫn còn trong ô nhưng bấm sang ngày khác thì theo ngày đã bấm
        for (to, want) in [(Go::Months(1), (2027, 2, 28)), (Go::Days(1), (2027, 3, 1)), (Go::Days(-7), (2027, 2, 22)), (Go::Day(day(2030, 2, 2)), (2030, 2, 2)), (Go::Months(-12), (2029, 2, 2))] {
            e.go(to);
            assert_eq!(at(&mut e, "31/1/2027").0, Ymd::new(want.0, want.1, want.2), "{to:?}");
        }
        // Đang gõ dở, hoặc xoá chữ: giữ nguyên ngày
        assert_eq!(at(&mut e, "2").0, Ymd::new(2029, 2, 2));
        assert_eq!(at(&mut e, "").0, Ymd::new(2029, 2, 2));
        e.go(Go::Today);
        assert_eq!(at(&mut e, "").0, from_jd(today));
        e.go(Go::Months(-12 * 9000));
        assert_eq!(at(&mut e, "").0, YEARS.0);
        e.on_hide();
        assert_eq!(at(&mut e, "").0, from_jd(today));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn picks_the_calendar_everywhere() {
        let sh = super::super::tests::shared("lunar");
        let mut e = Lunar::new(sh.clone());
        assert_eq!(e.filter(), Some("Vietnam"));
        // Tết 2030 lệch một ngày giữa Việt Nam và Trung Quốc
        assert_eq!(at(&mut e, "1/1/2030 âm"), (Ymd::new(2030, 2, 2), "1/1".into()));
        e.next_filter();
        assert_eq!((e.filter(), sh.config.borrow().get(CONFIG, "")), (Some("China"), "cn"));
        assert_eq!(at(&mut e, "1/1/2030 âm"), (Ymd::new(2030, 2, 3), "1/1".into()));
        // Máy tính dùng chung loại lịch
        let mut calc = calculator::Calculator::new(sh.clone());
        assert_eq!(calc.root(&Query::new("1/1/2030 âm"))[0].title, "Sunday, Feb 3, 2030");
        for _ in 0..3 { e.next_filter(); }
        assert_eq!(e.filter(), Some("Vietnam"));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    /// Kết quả copy là chiều còn lại của ngày đã gõ.
    #[test]
    fn copies_the_converted_date() {
        let sh = super::super::tests::shared("lunar-copy");
        let mut e = Lunar::new(sh.clone());
        let mut copied = |q: &str| {
            let mut c = Cx::default();
            ((e.list(&Query::new(q))[0].actions)()[0].run)(&mut c);
            match c.ops.into_iter().next() { Some(Op::Copy(Clip::Text(s))) => s, _ => panic!("{q}") }
        };
        assert_eq!(copied("1/1/2030 âm"), "Saturday, Feb 2, 2030");
        assert_eq!(copied("2/2/2030"), "1/1 lunar, Canh Tuất year");
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn finds_festivals_by_name() {
        let sh = super::super::tests::shared("lunar-list");
        let mut e = Lunar::new(sh.clone());
        let v = e.list(&Query::new("kitchen"));
        assert!(v[0].title == "Kitchen Gods' Day" && e.month().is_none());
        // Enter mở ngày đó trên lịch
        let mut c = Cx::default();
        ((v[0].actions)()[0].run)(&mut c);
        let [Op::Query(s)] = &c.ops[..] else { panic!() };
        assert_eq!(at(&mut e, s).1, "23/12");
        assert!(e.list(&Query::new("zzz")).is_empty() && e.month().is_none());
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn typing_the_name_opens_it() {
        let sh = super::super::tests::shared("lunar-first");
        let first = |raw: &str| {
            let q = Query::new(raw);
            let mut v: Vec<Item> = registry(&sh).iter_mut().flat_map(|e| e.root(&q)).collect();
            v.sort_by(|a, b| b.score.cmp(&a.score));
            v[0].key.clone()
        };
        assert_eq!((first("lịch âm"), first("lunar calendar")), ("cmd:lunar".into(), "cmd:lunar".into()));
        // Tắt tiện ích thì Máy tính vẫn trả lời ngày âm hôm nay
        sh.config.borrow_mut().set(LUNAR, "0");
        assert_eq!(first("lịch âm"), "calc:now");
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn commands_open_and_switch() {
        let sh = super::super::tests::shared("lunar-cmd");
        let mut e = Lunar::new(sh.clone());
        let mut keys = |q: &str| e.root(&Query::new(q)).into_iter().map(|i| i.key).collect::<Vec<_>>();
        for q in ["lunar", "lịch âm", "am lich", "lunar calendar"] {
            assert!(keys(q).contains(&"cmd:lunar".into()), "{q}: {:?}", keys(q));
        }
        assert_eq!(keys("lịch trung quốc"), ["cmd:lunar-cn"]);
        assert_eq!(keys("lunar korea"), ["cmd:lunar-kr"]);
        for q in ["", "trung", "lịch sử", "chrome"] {
            assert!(keys(q).is_empty(), "{q}: {:?}", keys(q));
        }
        let i = Extension::find(&mut Lunar::new(sh.clone()), "cmd:lunar-jp").unwrap();
        assert!(i.aliasable());
        ((i.actions)()[0].run)(&mut Cx::default());
        assert_eq!(cal(&sh), Cal::Jp);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
}
