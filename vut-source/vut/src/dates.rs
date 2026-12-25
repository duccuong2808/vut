//! Ngày giờ: âm lịch, thứ trong tuần, cộng trừ ngày, đếm ngày, giờ các nước.
//! Phần tính âm lịch nằm ở `lunar.rs`; loại lịch (Việt Nam, Trung Quốc…) lấy từ `Now::cal`.
//!
//! Danh sách cụm từ viết liền một chuỗi, cách nhau bằng `|` (gọn hơn mảng `&[&str]` cả trong nguồn lẫn trong exe).
use crate::{calc::Answer, i18n::{code, mark, tf, tn, tr}, lunar::{self, from_lunar, to_lunar, year_animal, Cal, Lunar}, search::{fold, fold_char}};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Ymd { pub y: i32, pub m: u32, pub d: u32 }
impl Ymd {
    pub const fn new(y: i32, m: u32, d: u32) -> Ymd { Ymd { y, m, d } }
}

// ───────────────────────── Lịch dương ─────────────────────────

/// Số ngày Julius (JDN) của một ngày dương lịch.
pub fn jd(t: Ymd) -> i64 {
    let (d, m, y) = (t.d as i64, t.m as i64, t.y as i64);
    let a = (14 - m) / 12;
    let y = y + 4800 - a;
    let m = m + 12 * a - 3;
    d + (153 * m + 2) / 5 + 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) - 32045
}
pub fn from_jd(j: i64) -> Ymd {
    let a = j + 32044;
    let b = (4 * a + 3).div_euclid(146097);
    let c = a - (b * 146097).div_euclid(4);
    let d = (4 * c + 3).div_euclid(1461);
    let e = c - (1461 * d).div_euclid(4);
    let m = (5 * e + 2).div_euclid(153);
    Ymd { d: (e - (153 * m + 2).div_euclid(5) + 1) as u32, m: (m + 3 - 12 * (m / 10)) as u32, y: (b * 100 + d - 4800 + m / 10) as i32 }
}
/// 0 = Chủ nhật.
pub fn weekday(j: i64) -> usize {
    (j + 1).rem_euclid(7) as usize
}
/// Thứ hai = 0 … Chủ nhật = 6 (tuần bắt đầu từ thứ Hai).
fn mon(j: i64) -> i64 {
    j.rem_euclid(7)
}
fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 => 28 + is_leap(y) as u32,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn days_in_year(y: i32) -> i64 {
    365 + is_leap(y) as i64
}
fn valid(t: Ymd) -> bool {
    (1..=12).contains(&t.m) && t.d >= 1 && t.d <= days_in_month(t.y, t.m) && (1..=9999).contains(&t.y)
}
/// Ngày theo giờ địa phương từ giây Unix và độ lệch múi giờ (phút).
pub fn local_jd(unix: i64, off_min: i32) -> i64 {
    (unix + off_min as i64 * 60).div_euclid(86400) + 2440588
}
fn unix_at(t: Ymd, minutes: i64) -> i64 {
    (jd(t) - 2440588) * 86400 + minutes * 60
}
/// Ngày đầu tháng.
fn first(y: i32, m: u32) -> i64 {
    jd(Ymd::new(y, m, 1))
}
fn month_add(y: i32, m: u32, k: i64) -> (i32, u32) {
    let total = y as i64 * 12 + (m as i64 - 1) + k;
    (total.div_euclid(12) as i32, (total.rem_euclid(12) + 1) as u32)
}
pub fn add_months(j: i64, k: i64) -> i64 {
    let t = from_jd(j);
    let (y, m) = month_add(t.y, t.m, k);
    jd(Ymd::new(y, m, t.d.min(days_in_month(y, m))))
}
/// Thứ `wd` lần thứ n trong tháng (n = −1: lần cuối).
fn nth_wd(y: i32, m: u32, wd: usize, n: i32) -> Option<i64> {
    if n < 0 {
        let last = first(y, m) + days_in_month(y, m) as i64 - 1;
        return Some(last - (weekday(last) as i64 - wd as i64).rem_euclid(7));
    }
    let j = first(y, m) + (wd as i64 - weekday(first(y, m)) as i64).rem_euclid(7) + (n as i64 - 1) * 7;
    (from_jd(j).m == m).then_some(j)
}
fn is_workday(j: i64) -> bool {
    mon(j) < 5
}
/// Số ngày thứ 2–6 trong [a, b), âm nếu b trước a.
fn workdays(a: i64, b: i64) -> i64 {
    let (lo, hi) = (a.min(b), a.max(b));
    let weeks = (hi - lo) / 7;
    (weeks * 5 + (lo + weeks * 7..hi).filter(|d| is_workday(*d)).count() as i64) * (b - a).signum()
}
fn add_workdays(mut j: i64, n: i64) -> i64 {
    let mut left = n.abs();
    while left > 0 {
        j += n.signum();
        left -= is_workday(j) as i64;
    }
    j
}

// ───────────────────────── Âm lịch ─────────────────────────

thread_local! {
    /// Loại lịch của câu đang đọc; `eval` và `lookup` đặt lại từ `Now::cal` ở mỗi lần gọi.
    static CAL: Cell<Cal> = const { Cell::new(Cal::Vn) };
}
fn cal() -> Cal {
    CAL.get()
}
fn lunar_of(j: i64) -> Lunar {
    to_lunar(from_jd(j), cal())
}
fn lunar_jd(d: u32, m: u32, y: i32) -> Option<i64> {
    lunar::day_of(d, m, y, cal())
}

// ───────────────────────── Hiển thị ─────────────────────────

const WEEKDAYS: [&str; 7] = [mark("Sunday"), mark("Monday"), mark("Tuesday"), mark("Wednesday"), mark("Thursday"), mark("Friday"), mark("Saturday")];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WORK_NOTE: &str = mark("Monday to Friday, holidays not excluded");

fn wd_name(j: i64) -> &'static str {
    tr(WEEKDAYS[weekday(j)])
}
pub fn short(j: i64) -> String {
    let t = from_jd(j);
    if code() == "vi" { format!("{}/{}/{}", t.d, t.m, t.y) } else { format!("{} {}, {}", &MONTHS[t.m as usize - 1][..3], t.d, t.y) }
}
/// "Tháng 12, 2026" / "December 2026".
pub fn month_title(y: i32, m: u32) -> String {
    if code() == "vi" { format!("Tháng {m}, {y}") } else { format!("{} {y}", MONTHS[m as usize - 1]) }
}
pub fn long(j: i64) -> String {
    format!("{}, {}", wd_name(j), short(j))
}
/// "17/11 âm lịch, năm Bính Ngọ"; lịch nước khác thì ghi thêm tên nước.
fn fmt_lunar(j: i64) -> String {
    let s = lunar::label(j, cal());
    if cal() == Cal::Vn { s } else { format!("{s} ({})", tr(cal().name())) }
}
fn hm(min_of_day: i64) -> String {
    format!("{:02}:{:02}", min_of_day.div_euclid(60).rem_euclid(24), min_of_day.rem_euclid(60))
}
/// "3 ngày", "2 tuần"… `p` là phút.
fn count(n: i64, unit: char) -> String {
    let n = n.unsigned_abs() as usize;
    match unit {
        'd' => tn(n, "{} day", "{} days"),
        'w' => tn(n, "{} week", "{} weeks"),
        'm' => tn(n, "{} month", "{} months"),
        'y' => tn(n, "{} year", "{} years"),
        'h' => tn(n, "{} hour", "{} hours"),
        _ => tn(n, "{} minute", "{} minutes"),
    }
}
fn work_label(n: i64) -> String {
    tn(n.unsigned_abs() as usize, "{} working day", "{} working days")
}
fn left(n: i64) -> String {
    tn(n as usize, "{} day left", "{} days left")
}
fn age_label(n: i32) -> String {
    tn(n as usize, "{} year old", "{} years old")
}
pub fn rel(n: i64) -> String {
    match n {
        0 => tr("today").into(),
        1 => tr("tomorrow").into(),
        -1 => tr("yesterday").into(),
        n if n > 0 => left(n),
        n => tn((-n) as usize, "{} day ago", "{} days ago"),
    }
}
/// "ngày hôm sau" / "ngày hôm trước".
fn off_day(k: i64) -> &'static str {
    if k > 0 { tr("next day") } else { tr("previous day") }
}
fn dur_label(min: i64) -> String {
    match (min.abs() / 60, min.abs() % 60) {
        (0, m) => count(m, 'p'),
        (h, 0) => count(h, 'h'),
        (h, m) => format!("{} {}", count(h, 'h'), count(m, 'p')),
    }
}
/// "1 năm 2 tháng 3 ngày" giữa hai ngày (chỉ khi cách nhau từ hơn một tháng).
fn ymd_span(a: i64, b: i64) -> Option<String> {
    let (a, b) = (a.min(b), a.max(b));
    if b - a < 32 {
        return None;
    }
    let (s, e) = (from_jd(a), from_jd(b));
    let mut months = (e.y - s.y) as i64 * 12 + e.m as i64 - s.m as i64;
    if add_months(a, months) > b {
        months -= 1;
    }
    let parts = [(months / 12, 'y'), (months % 12, 'm'), (b - add_months(a, months), 'd')];
    Some(parts.into_iter().filter(|p| p.0 > 0).map(|(n, u)| count(n, u)).collect::<Vec<_>>().join(" "))
}

fn answer(expr: String, display: String, note: String) -> Answer {
    Answer { raw: display.clone(), expr, display, note }
}
/// Số ngày (hoặc ngày làm việc) từ a đến b; ghi thêm vào `note`.
fn gap(expr: String, a: i64, b: i64, work: bool, mut note: Vec<String>) -> Option<Answer> {
    let shown = if work {
        note.push(tr(WORK_NOTE).into());
        work_label(workdays(a, b))
    } else {
        note.extend(ymd_span(a, b));
        let n = (b - a).abs();
        count(n, 'd') + &if n >= 14 { format!(" · {}", tf("{} weeks {} days", &[&(n / 7), &(n % 7)])) } else { String::new() }
    };
    Some(answer(expr, shown, note.join(" · ")))
}

// ───────────────────────── Cụm từ ─────────────────────────

/// `s` là một trong các cụm.
fn is(s: &str, list: &str) -> bool {
    list.split('|').any(|x| x == s)
}
/// Vị trí nhóm chứa từ `w`; nhóm cách nhau bằng `|`, các từ trong nhóm cách nhau bằng dấu cách.
fn group(w: &str, groups: &str) -> Option<usize> {
    groups.split('|').position(|g| g.split(' ').any(|x| x == w))
}
/// Bỏ cụm đầu tiên khớp ở đầu câu (theo nguyên từ, sau nó phải còn chữ).
fn pre<'a>(s: &'a str, list: &str) -> Option<&'a str> {
    list.split('|').find_map(|x| s.strip_prefix(x)?.strip_prefix(' '))
}
/// Như `pre`, ở cuối câu.
fn suf<'a>(s: &'a str, list: &str) -> Option<&'a str> {
    list.split('|').find_map(|x| s.strip_suffix(x)?.strip_suffix(' '))
}
/// Cụm đầu tiên nằm trọn trong câu (theo nguyên từ).
fn find<'a>(q: &str, list: &'a str) -> Option<&'a str> {
    let q = format!(" {q} ");
    let b = q.as_bytes();
    list.split('|').find(|p| q.match_indices(p).any(|(i, _)| b[i - 1] == b' ' && b[i + p.len()] == b' '))
}
fn has(q: &str, list: &str) -> bool {
    find(q, list).is_some()
}
fn words(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}
/// Thay một cụm (theo nguyên từ) trong câu.
fn swap(q: &str, from: &str, to: &str) -> String {
    words(&format!(" {q} ").replacen(&format!(" {from} "), &format!(" {to} "), 1)).join(" ")
}
fn digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}
fn year_token(w: &str) -> Option<i32> {
    w.parse().ok().filter(|y| w.len() == 4 && digits(w) && (1000..3000).contains(y))
}
/// Số viết bằng chữ: "hai", "ba", "five", "a".
fn num_word(w: &str) -> Option<i64> {
    group(w, "mot one a an|hai two|ba three|bon tu four|nam five|sau six|bay seven|tam eight|chin nine|muoi ten|eleven|twelve").map(|i| i as i64 + 1)
}
/// Số và đơn vị ở đầu câu: "3 ngày", "hai tuần", "90p". Trả về (số, đơn vị, số từ đã dùng).
fn quantity<'a>(w: &[&'a str], unit: impl Fn(&str) -> bool) -> Option<(i64, &'a str, usize)> {
    let t = *w.first()?;
    if let Ok(n) = t.parse() {
        return Some((n, w.get(1)?, 2));
    }
    if let (Some(n), Some(u)) = (num_word(t), w.get(1).filter(|u| unit(u))) {
        return Some((n, u, 2));
    }
    let k = t.find(|c: char| !c.is_ascii_digit()).filter(|k| *k > 0)?;
    Some((t[..k].parse().ok()?, &t[k..], 1))
}
/// "15:00", "3pm", "3:30 pm", "15h", "15h30", "9 gio". Trả về (phút trong ngày, số từ đã dùng).
fn parse_time(words: &[&str]) -> Option<(i64, usize)> {
    let mut core = *words.first()?;
    let next = words.get(1).copied().unwrap_or("");
    let (mut used, mut ampm) = (1, "");
    for s in ["am", "pm", "sa", "ch"] {
        if let Some(c) = core.strip_suffix(s).filter(|c| c.ends_with(|c: char| c.is_ascii_digit())) {
            (core, ampm) = (c, s);
            break;
        }
    }
    if ampm.is_empty() && is(next, "am|pm|sang|chieu|toi") && core.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        (ampm, used) = (next, 2);
    } else if ampm.is_empty() && next == "gio" && digits(core) {
        used = 2;
    }
    let (h, m) = match core.split_once([':', 'h']) {
        Some((h, m)) => (h, if m.is_empty() { "0" } else { m }),
        None if ampm.is_empty() && used == 1 => return None, // một con số trơn không phải giờ
        None => (core, "0"),
    };
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    let h = match ampm {
        "am" | "sa" | "sang" if h == 12 => 0,
        "pm" | "ch" | "chieu" | "toi" if h < 12 => h + 12,
        _ => h,
    };
    ((0..60).contains(&m) && (0..24).contains(&h)).then_some((h * 60 + m, used))
}
/// Cả cụm là một giờ: "8h", "17:30", "5 pm", "9 gio sang".
fn whole_time(s: &str) -> Option<i64> {
    let w = words(s);
    parse_time(&w).filter(|t| t.1 == w.len()).map(|t| t.0)
}

// ───────────────────────── Đọc câu hỏi ─────────────────────────

pub struct Now {
    pub unix: i64,
    /// Độ lệch giờ máy so với UTC, phút.
    pub off_min: i32,
    /// Loại âm lịch dùng để đọc và hiển thị.
    pub cal: Cal,
}
impl Now {
    pub fn today(&self) -> i64 {
        local_jd(self.unix, self.off_min)
    }
    /// Phút trong ngày theo giờ máy.
    fn minute(&self) -> i64 {
        (self.unix + self.off_min as i64 * 60).div_euclid(60).rem_euclid(1440)
    }
}

/// Cách hiểu một ngày: dương lịch, nhập theo âm lịch, hay hỏi âm lịch của ngày đó.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Solar, Lunar, AskLunar }

/// Một ngày đã đọc được. `roll`: ngày dương không ghi năm, đã qua thì có thể hiểu là năm sau.
struct D { j: i64, label: String, kind: Kind, roll: bool }
fn day(j: i64, label: String) -> D {
    D { j, label, kind: Kind::Solar, roll: false }
}

// Cụm hỏi bị bỏ đi trước khi đọc ngày
const ASK_LUNAR: &str = "la ngay bao nhieu am lich|la ngay bao nhieu am|la ngay may am lich|la ngay may am|ngay may am lich|ngay may am|\
    la bao nhieu am|bao nhieu am|sang am lich|sang am|ra am lich|ra am|doi sang am|in lunar|to lunar|lunar date";
const ASK: &str = "la thu may|thu may|la thu gi|thu gi|la ngay may|ngay may|la ngay bao nhieu|ngay bao nhieu|la ngay gi|ngay gi|\
    la ngay nao duong lich|duong lich la ngay nao|duong lich la ngay may|la ngay nao|ngay nao|sang duong lich|sang duong|\
    ra duong lich|ra duong|doi sang duong|duong lich|is what day|what day is it|what day|weekday|in gregorian|to solar|what date";
const ASK_PRE: &str = "xem lich|xem|tra cuu|tra|doi|chuyen|cho toi biet|cho biet|lich ngay|what is|what's|whats|convert|check";

/// Bỏ các cụm hỏi ("… là thứ mấy", "… sang âm"). Trả về (phần còn lại, có hỏi, hỏi âm lịch).
fn strip_ask(q: &str) -> (String, bool, bool) {
    let padded = format!(" {q}");
    let (mut s, mut asked, mut lunar) = (padded.as_str(), false, false);
    while let Some((r, l)) = suf(s, ASK_LUNAR).map(|r| (r, true)).or_else(|| suf(s, ASK).map(|r| (r, false))) {
        (s, asked, lunar) = (r, true, lunar | l);
    }
    let s = s.trim();
    let r = pre(s, ASK_PRE);
    (r.unwrap_or(s).into(), asked || r.is_some(), lunar)
}

/// Câu đã bỏ dấu, dấu câu và khoảng trắng thừa. None nếu trống hoặc quá dài.
fn clean(input: &str) -> Option<String> {
    let q = words(&fold(input).replace([',', '?', '!'], " ")).join(" ");
    (!q.is_empty() && q.len() <= 80).then_some(q)
}

/// Đọc cả câu như một ngày, nhận cả "15/8" trơn. Trả về (JDN, nhập theo âm lịch).
pub fn lookup(input: &str, now: &Now) -> Option<(i64, bool)> {
    CAL.set(now.cal);
    let (q, ..) = strip_ask(&clean(input)?);
    let d = date_expr(&q, now.today(), true)?;
    Some((d.j, d.kind == Kind::Lunar))
}

pub fn eval(input: &str, now: &Now) -> Option<Answer> {
    CAL.set(now.cal);
    let q = clean(input)?;
    if let Some(a) = zones(&q, now).or_else(|| special(&q, now)) {
        return Some(a);
    }
    let today = now.today();
    let (mut q, asked, ask_lunar) = strip_ask(&q);
    if q.is_empty() {
        return asked.then(|| one_day(day(today, tr("Today").into()), today, ask_lunar));
    }
    // "ngày làm việc": tính như ngày thường nhưng chỉ đếm thứ 2–6
    let work = find(&q, "ngay lam viec|working days|working day|business days|business day|workdays|workday");
    if let Some(p) = work {
        q = swap(&q, p, if p.starts_with('n') { "ngay" } else if p.ends_with('s') { "days" } else { "day" });
    }
    let work = work.is_some();
    between(&q, today, work)
        .or_else(|| countdown(&q, now, work))
        .or_else(|| since(&q, today, work))
        .or_else(|| relative(&q, today, work))
        .or_else(|| if work { None } else { date_expr(&q, today, asked).map(|d| one_day(d, today, ask_lunar)) })
}

fn one_day(d: D, today: i64, ask_lunar: bool) -> Answer {
    let (mut display, mut other) = (long(d.j), fmt_lunar(d.j));
    if ask_lunar || d.kind == Kind::AskLunar {
        std::mem::swap(&mut display, &mut other);
    }
    let mut note = vec![other, tf("Day {}", &[&lunar::day_name(d.j, cal())])];
    note.extend(term_starting(d.j).map(term_label));
    if d.j != today {
        note.push(rel(d.j - today));
    }
    answer(d.label, display, note.join(" · "))
}

/// Khoảng cách giữa hai ngày, hoặc hai giờ trong ngày.
fn between(q: &str, today: i64, work: bool) -> Option<Answer> {
    let body = pre(q, "khoang cach tu|so ngay tu|how many days from|how many days between|days between|days from|tu|from|between").unwrap_or(q);
    "den|toi|to|->|and|va|-|until|till".split('|').find_map(|sep| {
        let (a, b) = body.split_once(&format!(" {sep} "))?;
        if let (false, Some(x), Some(y)) = (work, whole_time(a), whole_time(b)) {
            let next = if y < x { format!(" ({})", off_day(1)) } else { String::new() };
            return Some(answer(format!("{} → {}", hm(x), hm(y)), dur_label((y - x).rem_euclid(1440)), tf("{} to {}", &[&hm(x), &hm(y)]) + &next));
        }
        let (x, y) = (date_expr(a, today, true)?.j, date_expr(b, today, true)?.j);
        gap(format!("{} → {}", short(x), short(y)), x, y, work, vec![tf("{} to {}", &[&long(x), &long(y)])])
    })
}

const UNTIL_PRE: &str = "con bao nhieu ngay nua den|con bao nhieu ngay nua toi|con bao nhieu ngay nua la|con bao nhieu ngay den|con bao nhieu ngay toi|\
    con may ngay nua den|con may ngay nua toi|con may ngay nua la|con may ngay den|con may ngay toi|\
    bao nhieu ngay den|bao nhieu ngay toi|may ngay den|may ngay toi|so ngay den|bao nhieu ngay nua den|bao nhieu ngay nua toi|bao nhieu ngay nua la|\
    may ngay nua den|may ngay nua toi|may ngay nua la|con bao nhieu tuan nua den|con bao nhieu tuan den|con may tuan nua den|\
    con bao nhieu thang nua den|con bao nhieu thang den|con bao lau nua den|con bao lau nua toi|con bao lau nua la|con bao lau den|con bao lau toi|\
    bao lau nua den|bao lau nua toi|bao lau nua la|bao lau den|bao lau toi|dem nguoc den|dem nguoc toi|dem nguoc|\
    how many days until|how many days till|how many days to|how long until|how long till|days until|days till|days to|\
    time until|until|till|countdown to|countdown";
const UNTIL_SUF: &str = "con bao nhieu ngay nua|con bao nhieu ngay|con may ngay nua|con may ngay|con bao lau nua|con bao lau|\
    con bao nhieu tuan nua|con bao nhieu tuan|con bao nhieu thang nua|con bao nhieu thang|\
    bao nhieu ngay nua|may ngay nua|bao lau nua|how many days|countdown";

/// Còn bao lâu đến một ngày (hoặc một giờ hôm nay).
fn countdown(q: &str, now: &Now, work: bool) -> Option<Answer> {
    let today = now.today();
    let rest = pre(q, UNTIL_PRE).or_else(|| suf(q, UNTIL_SUF))?;
    if let (false, Some(m)) = (work, whole_time(pre(rest, "ngay|luc").unwrap_or(rest))) {
        let d = m - now.minute();
        return Some(answer(hm(m), dur_label(d.rem_euclid(1440)), format!("{} · {}", hm(m), rel((d <= 0) as i64))));
    }
    let mut x = date_expr(rest, today, true)?;
    // "còn bao lâu đến 15/3" khi 15/3 năm nay đã qua: hiểu là năm sau
    if x.roll && x.j < today {
        let t = from_jd(x.j);
        let next = Ymd::new(t.y + 1, t.m, t.d);
        if valid(next) {
            x = day(jd(next), short(jd(next)));
        }
    }
    gap(x.label, today, x.j, work, vec![long(x.j), rel(x.j - today)])
}

const SINCE_PRE: &str = "da bao nhieu ngay ke tu|da bao nhieu ngay tu|bao nhieu ngay ke tu|bao nhieu ngay tu|da qua bao nhieu ngay tu|duoc bao nhieu ngay tu|\
    da bao lau ke tu|da bao lau tu|bao lau ke tu|bao lau tu|ke tu|how many days since|how long since|days since|time since|since";
const SINCE_SUF: &str = "den nay la bao nhieu ngay|den nay duoc bao nhieu ngay|den nay|toi nay|den hom nay|toi hom nay|den gio|toi gio|den bay gio|\
    da bao nhieu ngay|duoc bao nhieu ngay|bao nhieu ngay roi|duoc may ngay|da may ngay|till now|until now|to now|to today";

/// Đã bao lâu kể từ một ngày.
fn since(q: &str, today: i64, work: bool) -> Option<Answer> {
    let a = pre(q, SINCE_PRE);
    let s = a.unwrap_or(q);
    let rest = suf(s, SINCE_SUF).or(a)?;
    let x = date_expr(pre(rest, "tu|ke tu|from").unwrap_or(rest), today, true)?;
    gap(x.label, x.j, today, work, vec![long(x.j), rel(x.j - today)])
}

fn unit_of(w: &str) -> Option<char> {
    group(w, "ngay day days d|tuan week weeks w|thang month months|nam year years y").map(|i| ['d', 'w', 'm', 'y'][i])
}
/// Bỏ từ chỉ hướng ở cuối câu: (phần còn lại, 1 hoặc −1).
fn direction<'a>(s: &'a str, later: &str, ago: &str) -> Option<(&'a str, i64)> {
    suf(s, later).map(|r| (r, 1)).or_else(|| suf(s, ago).map(|r| (r, -1)))
}

/// Đọc "30 ngày nữa", "in 2 weeks", "+3 tháng", "tuần sau", "hai tuần ba ngày trước".
/// `need_sign`: phải có hướng (nữa / trước / in / +). Trả về (ngày đích, nhãn kiểu "+ 2 tuần").
fn shift(s: &str, start: i64, need_sign: bool, work: bool) -> Option<(i64, String)> {
    let (mut s, mut sign) = pre(s, "in|sau|next|after").map(|r| (r, 1)).or_else(|| pre(s, "last").map(|r| (r, -1))).unwrap_or((s, 0));
    if let Some(r) = s.strip_prefix(['+', '-']) {
        (s, sign) = (r.trim(), if s.starts_with('+') { 1 } else { -1 });
    }
    (s, sign) = direction(s, "nua|sau|toi|later|from now|after", "truoc|ago|before|ngoai|roi").unwrap_or((s, sign));
    let w = words(s);
    if w.is_empty() || (sign == 0 && need_sign) {
        return None;
    }
    let sign = if sign < 0 { -1 } else { 1 };
    let (mut days, mut months, mut labels, mut i) = (0, 0, vec![], 0);
    while i < w.len() {
        let (n, unit, used) = quantity(&w[i..], |u| unit_of(u).is_some()).unwrap_or((1, w[i], 1));
        let u = unit_of(unit)?;
        if n > 100_000 || (work && u != 'd') {
            return None;
        }
        match u {
            'd' => days += n,
            'w' => days += n * 7,
            'm' => months += n,
            _ => months += n * 12,
        }
        labels.push(if work { work_label(n) } else { count(n, u) });
        i += used;
    }
    let target = if work { add_workdays(start, sign * days) } else { add_months(start, sign * months) + sign * days };
    Some((target, format!("{} {}", if sign > 0 { "+" } else { "−" }, labels.join(" "))))
}

fn relative(q: &str, today: i64, work: bool) -> Option<Answer> {
    // "<ngày> + 30 ngày", "+30 ngày", "30 ngày nữa", "in 30 days", "100 ngày trước", "tuần sau"
    let split = q.rsplit_once(" + ").map(|(b, r)| (b, r.to_string())).or_else(|| q.rsplit_once(" - ").map(|(b, r)| (b, format!("-{r}"))));
    let (base, target, label) = match split {
        Some((b, r)) => {
            let b = date_expr(b, today, true)?;
            let (t, l) = shift(&r, b.j, false, work)?;
            (b.label, t, l)
        }
        None => {
            let (t, l) = shift(q, today, true, work)?;
            (tr("Today").into(), t, l)
        }
    };
    let mut note = vec![fmt_lunar(target)];
    if target != today {
        note.push(rel(target - today));
    }
    if work {
        note.push(tr(WORK_NOTE).into());
    }
    Some(answer(format!("{base} {label}"), long(target), note.join(" · ")))
}

/// Đọc một ngày. `loose` cho phép "d/m" trơn và các mốc như "nay".
fn date_expr(s: &str, today: i64, loose: bool) -> Option<D> {
    let mut s = s.trim();
    for x in "la thu may|thu may|la ngay gi|ngay gi|what day|weekday|is what day".split('|') {
        s = suf(s, x).unwrap_or(s);
    }
    if let Some(d) = word_day(s, today, loose) {
        return Some(d);
    }
    let bare = suf(s, "am lich|al|am|lunar|(am)|(al)");
    if let Some(r) = bare {
        s = r;
        // "ngày mai âm lịch": hỏi âm lịch của một ngày gọi bằng tên
        if let Some(d) = word_day(s, today, loose) {
            return Some(D { kind: Kind::AskLunar, ..d });
        }
    }
    let (lunar, mut loose_md) = (bare.is_some(), loose);
    for x in "ngay|date|on|hom".split('|') {
        if let Some(r) = pre(s, x) {
            (s, loose_md) = (r, true);
        }
    }
    month_words(s, today, lunar, loose_md)
        .or_else(|| numeric(s, today, lunar, loose_md))
        .or_else(|| shift(s, today, true, false).filter(|_| loose).map(|(j, _)| day(j, short(j))))
}

/// "23/12", "23/12/2026", "2026-12-23", "15/8 âm".
fn numeric(s: &str, today: i64, lunar: bool, loose: bool) -> Option<D> {
    let parts: Vec<&str> = s.split(['/', '-', '.']).collect();
    if parts.iter().any(|p| p.is_empty() || p.len() > 4 || !digits(p)) {
        return None;
    }
    let n: Vec<i32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    // Ba phần thì năm phải đủ 4 chữ số, để "10-5-3" vẫn là phép trừ
    match n[..] {
        [y, m, d] if parts[0].len() == 4 => resolve(d, m as u32, Some(y), today, lunar),
        [d, m, y] if parts[2].len() == 4 => resolve(d, m as u32, Some(y), today, lunar),
        [d, m] if lunar || loose => resolve(d, m as u32, None, today, lunar),
        _ => None,
    }
}

/// Ngày d tháng m (năm y nếu có), dương hoặc âm lịch.
fn resolve(d: i32, m: u32, y: Option<i32>, today: i64, lunar: bool) -> Option<D> {
    if !(1..=31).contains(&d) || !(1..=12).contains(&m) {
        return None;
    }
    if lunar {
        let ly = y.unwrap_or_else(|| lunar_of(today).y);
        let mut j = lunar_jd(d as u32, m, ly)?;
        if y.is_none() && j < today {
            j = lunar_jd(d as u32, m, ly + 1)?;
        }
        let label = lunar_label(d as u32, m) + &y.map_or(String::new(), |y| format!(" {y}"));
        return Some(D { j, label, kind: Kind::Lunar, roll: false });
    }
    let t = Ymd::new(y.unwrap_or_else(|| from_jd(today).y), m, d as u32);
    valid(t).then(|| D { roll: y.is_none(), ..day(jd(t), short(jd(t))) })
}
fn lunar_label(d: u32, m: u32) -> String {
    format!("{d}/{m} {}", tr("lunar"))
}

fn month_name(w: &str) -> Option<u32> {
    MONTHS.iter().position(|n| n.eq_ignore_ascii_case(w) || n[..3].eq_ignore_ascii_case(w) || (w == "sept" && *n == "September")).map(|i| i as u32 + 1)
}
/// Tháng viết sau chữ "tháng": "5", "năm", "giêng", "chạp" ("tháng một" âm lịch là tháng 11).
fn month_num(w: &str, lunar: bool) -> Option<u32> {
    match w {
        "gieng" => Some(1),
        "chap" => Some(12),
        "mot" => Some(if lunar { 11 } else { 1 }),
        _ => w.parse().ok().filter(|m| (1..=12).contains(m)).or_else(|| num_word(w).filter(|n| (2..=10).contains(n)).map(|n| n as u32)),
    }
}
/// "tháng này", "tháng sau", "last month".
fn near_month(w: &[&str], t: Ymd) -> Option<(i32, u32)> {
    let k = match w {
        ["thang", "nay"] | ["this", "month"] => 0,
        ["thang", "sau" | "toi"] | ["next", "month"] => 1,
        ["thang", "truoc"] | ["last", "month"] => -1,
        _ => return None,
    };
    Some(month_add(t.y, t.m, k))
}

/// Ngày âm thứ d của tháng âm hiện tại (k = 0) hoặc tháng sau (k = 1).
fn lunar_in_month(d: u32, today: i64, k: i64) -> Option<i64> {
    let mut start = today - lunar_of(today).d as i64 + 1;
    for _ in 0..k {
        start += if lunar_of(start + 29).d == 1 { 29 } else { 30 };
    }
    let j = start + d as i64 - 1;
    (lunar_of(j).d == d).then_some(j)
}

/// "15 tháng 5", "15 may 2027", "may 15", "mùng 1 tết", "rằm tháng 7", "28 tết", "tháng 6".
fn month_words(s: &str, today: i64, lunar: bool, loose: bool) -> Option<D> {
    let all = words(s);
    // Năm ghi ở cuối: "... 2027" hoặc "... năm 2027"
    let (w, year) = match all.as_slice() {
        [rest @ .., "nam", y] if year_token(y).is_some() => (rest, year_token(y)),
        [rest @ .., y] if rest.len() >= 2 && year_token(y).is_some() => (rest, year_token(y)),
        w => (w, None),
    };
    let num = |t: &str| t.parse::<u32>().ok();
    let lunar_day = |j: i64| {
        let l = lunar_of(j);
        D { label: lunar_label(l.d, l.m), kind: Kind::Lunar, ..day(j, String::new()) }
    };
    let solar = |d: &str, m: Option<u32>| resolve(num(d)? as i32, m?, year, today, false);
    // Mùng, rằm, tết: luôn là âm lịch
    let mung = w.first() == Some(&"mung");
    if let ["mung", d, "tet"] | [d, "tet"] = w {
        let d = num(d)?;
        // "30 Tết" khi tháng Chạp thiếu: đêm giao thừa
        if d >= 29 && !mung && year.is_none() {
            let eve = HOLIDAYS.iter().find(|h| matches!(h.1, Eve)).and_then(|h| hol_next(h, today));
            if let Some(eve) = eve.filter(|e| d == 30 || lunar_of(*e).d == d) {
                return Some(day(eve, tr("Lunar New Year's Eve").into()));
            }
        }
        let m = if mung || d <= 10 { 1 } else { 12 };
        if year.is_some() {
            return resolve(d as i32, m, year, today, true);
        }
        // Tháng Chạp và tháng Giêng quanh Tết gần nhất
        let cur = lunar_of(today).y;
        let grace = if m == 1 { 3 } else { 0 };
        return (cur - 1..=cur + 1).filter_map(|y| lunar_jd(d, m, y)).find(|j| *j >= today - grace).map(lunar_day);
    }
    if let ["mung", _, r @ ..] | ["ram", r @ ..] = w {
        let d = if mung { num(w[1])? } else { 15 };
        return match r {
            [] => lunar_in_month(d, today, 0).filter(|j| *j >= today).or_else(|| lunar_in_month(d, today, 1)),
            ["thang", "nay"] => lunar_in_month(d, today, 0),
            ["thang", "sau" | "toi"] => lunar_in_month(d, today, 1),
            ["thang", m] => return resolve(d as i32, month_num(m, true)?, year, today, true),
            _ => None,
        }.map(lunar_day);
    }
    match w {
        // "15 tháng 5", "15 thg 5"
        [d, "thang" | "thg", m] => resolve(num(d)? as i32, month_num(m, lunar)?, year, today, lunar),
        // "15 may", "15 of may", "may 15"
        [d, mn] | [d, "of", mn] if month_name(mn).is_some() => solar(d, month_name(mn)),
        [mn, d] if month_name(mn).is_some() => solar(d, month_name(mn)),
        // "tháng 6", "june 2027": ngày đầu tháng
        ["thang", m] if loose || year.is_some() => resolve(1, month_num(m, lunar)?, year, today, lunar),
        [mn] if loose || year.is_some() => solar("1", month_name(mn)),
        _ => None,
    }
}

/// Thứ trong tuần: (0 = Chủ nhật, số từ đã dùng, là dạng viết tắt).
fn weekday_word(w: &[&str]) -> Option<(usize, usize, bool)> {
    match w {
        ["chu", "nhat", ..] => Some((0, 2, false)),
        ["thu", b, ..] => group(b, "2 hai|3 ba|4 tu bon|5 nam|6 sau|7 bay").map(|i| (i + 1, 2, false)),
        [a, ..] => WEEKDAYS.iter().position(|f| f.eq_ignore_ascii_case(a)).map(|i| (i, 1, false))
            .or_else(|| group(a, "cn sun|t2 mon|t3 tue tues|t4 wed|t5 thur thurs|t6 fri|t7 sat").map(|i| (i, 1, true))),
        [] => None,
    }
}

/// "thứ 6", "thứ 6 tuần sau", "chủ nhật này", "next friday", "thứ 2 tới".
fn weekday_day(s: &str, today: i64, loose: bool) -> Option<D> {
    let all = words(s);
    let pre = group(all.first()?, "last|this|next").map(|i| i as i64 - 1);
    let w = &all[pre.is_some() as usize..];
    let (wd, used, short) = weekday_word(w)?;
    // None: lần tới (kể cả hôm nay); 99: lần tới sau hôm nay; −99: lần gần nhất trước hôm nay; k: tuần thứ k tính từ tuần này
    let week = match w[used..].join(" ").as_str() {
        "" => pre,
        "nay" | "tuan nay" | "this week" => Some(0),
        "tuan sau" | "tuan toi" | "next week" => Some(1),
        "tuan truoc" | "tuan roi" | "last week" => Some(-1),
        "tuan sau nua" | "tuan toi nua" | "tuan kia" => Some(2),
        "toi" | "sap toi" | "sau" => Some(99),
        "truoc" | "vua roi" | "roi" | "vua qua" => Some(-99),
        _ => return None,
    };
    if short && week.is_none() && !loose {
        return None;
    }
    let ahead = wd as i64 - weekday(today) as i64;
    let j = match week {
        None => today + ahead.rem_euclid(7),
        Some(99) => today + (ahead - 1).rem_euclid(7) + 1,
        Some(-99) => today - (-ahead - 1).rem_euclid(7) - 1,
        Some(k) => today - mon(today) + k * 7 + (wd as i64 + 6) % 7,
    };
    Some(day(j, wd_name(j).into()))
}

/// Đầu / cuối tuần, tháng, quý, năm: (cụm từ, mốc, cộng số tuần hoặc tháng, cộng số ngày).
/// Mốc: đầu tuần (w), tháng (m), quý (q), năm (y) hiện tại.
static PERIODS: &[(&str, char, i64, i64)] = &[
    ("dau tuan|dau tuan nay|start of week|start of the week|start of this week|beginning of the week", 'w', 0, 0),
    ("giua tuan|giua tuan nay|midweek", 'w', 0, 2),
    ("cuoi tuan|cuoi tuan nay|weekend|this weekend", 'w', 0, 5),
    ("het tuan|het tuan nay|end of week|end of the week|end of this week", 'w', 1, -1),
    ("dau tuan sau|dau tuan toi|start of next week", 'w', 1, 0),
    ("cuoi tuan sau|cuoi tuan toi|next weekend", 'w', 1, 5),
    ("het tuan sau|end of next week", 'w', 2, -1),
    ("dau tuan truoc|start of last week", 'w', -1, 0),
    ("cuoi tuan truoc|cuoi tuan roi|last weekend", 'w', -1, 5),
    ("dau thang|dau thang nay|start of month|start of the month|start of this month|beginning of the month", 'm', 0, 0),
    ("giua thang|giua thang nay|mid month", 'm', 0, 14),
    ("cuoi thang|cuoi thang nay|het thang|het thang nay|end of month|end of the month|end of this month", 'm', 1, -1),
    ("dau thang sau|dau thang toi|start of next month", 'm', 1, 0),
    ("giua thang sau", 'm', 1, 14),
    ("cuoi thang sau|cuoi thang toi|het thang sau|end of next month", 'm', 2, -1),
    ("dau thang truoc|start of last month", 'm', -1, 0),
    ("cuoi thang truoc|het thang truoc|end of last month", 'm', 0, -1),
    ("dau quy|dau quy nay|start of quarter|start of this quarter", 'q', 0, 0),
    ("cuoi quy|cuoi quy nay|het quy|het quy nay|end of quarter|end of this quarter", 'q', 3, -1),
    ("dau quy sau|start of next quarter", 'q', 3, 0),
    ("cuoi quy sau|het quy sau|end of next quarter", 'q', 6, -1),
    ("dau nam|dau nam nay|start of year|start of the year|start of this year", 'y', 0, 0),
    ("giua nam|giua nam nay|mid year", 'y', 6, 0),
    ("cuoi nam|cuoi nam nay|het nam|het nam nay|end of year|end of the year|end of this year", 'y', 12, -1),
    ("dau nam sau|dau nam toi|start of next year", 'y', 12, 0),
    ("cuoi nam sau|het nam sau|end of next year", 'y', 24, -1),
    ("dau nam truoc|dau nam ngoai|start of last year", 'y', -12, 0),
    ("cuoi nam truoc|cuoi nam ngoai|end of last year", 'y', 0, -1),
];
fn period(s: &str, today: i64) -> Option<i64> {
    let &(_, base, k, add) = PERIODS.iter().find(|p| is(s, p.0))?;
    if base == 'w' {
        let j = today - mon(today) + k * 7 + add;
        // "cuối tuần" vào Chủ nhật là chính hôm nay
        return Some(if (k, add) == (0, 5) { j.max(today) } else { j });
    }
    let t = from_jd(today);
    let (y, m) = month_add(t.y, match base { 'm' => t.m, 'q' => (t.m - 1) / 3 * 3 + 1, _ => 1 }, k);
    Some(first(y, m) + add)
}

/// Các ngày gọi bằng tên: hôm nay, thứ 6, cuối tháng, Tết, đông chí…
fn word_day(s: &str, today: i64, loose: bool) -> Option<D> {
    const NEAR: [(&str, i64, &str); 5] = [
        ("hom nay|today|am lich|lich am|am lich hom nay|hom nay am lich|hom nay la|ngay hom nay|bua nay|nay|bay gio|hien tai|now|luc nay", 0, mark("Today")),
        ("ngay mai|tomorrow|mai", 1, mark("Tomorrow")),
        ("hom qua|yesterday|ngay hom qua|bua qua", -1, mark("Yesterday")),
        ("ngay kia|ngay mot|day after tomorrow", 2, mark("Day after tomorrow")),
        ("hom kia|day before yesterday", -2, mark("Day before yesterday")),
    ];
    if let Some(x) = NEAR.iter().find(|x| is(s, x.0)) {
        // "nay", "mai"… đứng một mình dễ trùng tên khác, chỉ nhận trong câu
        return (loose || !is(s, "nay|mai|bay gio|hien tai|now|luc nay")).then(|| day(today + x.1, tr(x.2).into()));
    }
    if let Some(i) = term_named(s) {
        return Some(day(term_day(today, i)?, term_label(i)));
    }
    holiday(s, today)
        .or_else(|| weekday_day(s, today, loose))
        .or_else(|| nth_weekday_day(s, today).or_else(|| period(s, today)).map(|j| day(j, short(j))))
}

/// "thứ 2 đầu tiên của tháng 5", "chủ nhật cuối cùng tháng này", "first monday of may", "last friday of next month".
fn nth_weekday_day(s: &str, today: i64) -> Option<i64> {
    let w = words(s);
    let (n, wd, rest, of) = if let Some(i) = group(w.first()?, "last|first|second|third|fourth|fifth") {
        let (wd, used, _) = weekday_word(&w[1..])?;
        (if i == 0 { -1 } else { i as i32 }, wd, &w[1 + used..], "of")
    } else {
        let (wd, used, _) = weekday_word(&w)?;
        let (n, k) = match &w[used..] {
            ["dau", "tien", ..] => (1, 2),
            ["thu", x, ..] => (group(x, "nhat|hai 2|ba 3|tu 4")? as i32 + 1, 2),
            ["cuoi", "cung", ..] => (-1, 2),
            ["cuoi", ..] => (-1, 1),
            _ => return None,
        };
        (n, wd, &w[used + k..], "cua")
    };
    let rest = rest.strip_prefix(&[of]).unwrap_or(rest);
    let t = from_jd(today);
    let (y, m) = near_month(rest, t).or_else(|| Some(match rest {
        ["the", "month"] | [] => (t.y, t.m),
        ["thang", m] => (t.y, month_num(m, false)?),
        ["thang", m, y] | ["thang", m, "nam", y] => (year_token(y)?, month_num(m, false)?),
        [mn] => (t.y, month_name(mn)?),
        [mn, y] => (year_token(y)?, month_name(mn)?),
        _ => return None,
    }))?;
    nth_wd(y, m, wd, n)
}

// ───────────────────────── Ngày lễ ─────────────────────────

#[derive(Clone, Copy)]
enum When {
    /// Ngày, tháng âm lịch
    L(u32, u32),
    /// Như L nhưng luôn theo lịch Việt Nam
    Vn(u32, u32),
    /// Ngày, tháng dương lịch
    S(u32, u32),
    /// Tháng, thứ, lần thứ mấy (−1 là cuối), cộng thêm ngày
    N(u32, usize, i32, i64),
    Easter,
    /// Giao thừa: ngày trước mùng 1 Tết
    Eve,
}
use When::*;
/// Tên hiển thị, thời điểm, có trong danh sách "ngày lễ sắp tới", các cách gọi.
struct Hol(&'static str, When, bool, &'static str);
static HOLIDAYS: &[Hol] = &[
    Hol(mark("Lunar New Year"), L(1, 1), true, "tet|tet nguyen dan|tet am|tet am lich|lunar new year|chinese new year"),
    Hol(mark("Lunar New Year's Eve"), Eve, true, "giao thua|dem giao thua|new year's eve lunar"),
    Hol(mark("Mid-Autumn Festival"), L(15, 8), true, "trung thu|tet trung thu|mid autumn|mid autumn festival"),
    Hol(mark("Vu Lan"), L(15, 7), true, "vu lan|le vu lan|xa toi|xa toi vong nhan|ram thang bay"),
    Hol(mark("Hung Kings' Festival"), Vn(10, 3), true, "gio to|gio to hung vuong|le hoi den hung"),
    Hol(mark("Doan Ngo Festival"), L(5, 5), true, "doan ngo|tet doan ngo|tet giet sau bo"),
    Hol(mark("Kitchen Gods' Day"), L(23, 12), true, "ong tao|ong cong ong tao|tao quan|cung ong tao"),
    Hol(mark("Lantern Festival"), L(15, 1), true, "ram thang gieng|tet nguyen tieu|nguyen tieu"),
    Hol(mark("Buddha's Birthday"), L(15, 4), true, "phat dan|le phat dan|dai le phat dan"),
    Hol(mark("Cold Food Festival"), L(3, 3), false, "han thuc|tet han thuc"),
    Hol(mark("God of Wealth Day"), L(10, 1), false, "via than tai|than tai|ngay than tai"),
    Hol(mark("New Year's Day"), S(1, 1), true, "tet duong|tet duong lich|nam moi|new year|new year's day"),
    Hol(mark("Valentine's Day"), S(14, 2), true, "valentine|le tinh nhan|valentine's day"),
    Hol(mark("Doctors' Day"), S(27, 2), false, "thay thuoc|thay thuoc viet nam"),
    Hol(mark("International Women's Day"), S(8, 3), true, "quoc te phu nu|women's day"),
    Hol(mark("White Day"), S(14, 3), false, "valentine trang|white day"),
    Hol(mark("April Fools' Day"), S(1, 4), false, "ca thang tu|april fool|april fools|april fools' day"),
    Hol(mark("Reunification Day"), S(30, 4), true, "giai phong|giai phong mien nam|thong nhat|reunification day"),
    Hol(mark("Labour Day"), S(1, 5), true, "quoc te lao dong|lao dong|labor day|labour day|may day"),
    Hol(mark("Dien Bien Phu Victory"), S(7, 5), false, "dien bien phu|chien thang dien bien phu"),
    Hol(mark("Ho Chi Minh's Birthday"), S(19, 5), false, "sinh nhat bac|sinh nhat bac ho"),
    Hol(mark("Children's Day"), S(1, 6), true, "quoc te thieu nhi|tet thieu nhi|thieu nhi|children's day"),
    Hol(mark("Press Day"), S(21, 6), false, "bao chi|bao chi cach mang|nha bao"),
    Hol(mark("Vietnamese Family Day"), S(28, 6), false, "gia dinh|gia dinh viet nam"),
    Hol(mark("Martyrs' Day"), S(27, 7), false, "thuong binh liet si|thuong binh|liet si"),
    Hol(mark("August Revolution Day"), S(19, 8), false, "cach mang thang tam|cach mang thang 8"),
    Hol(mark("National Day"), S(2, 9), true, "quoc khanh|national day"),
    Hol(mark("Entrepreneurs' Day"), S(13, 10), false, "doanh nhan|doanh nhan viet nam"),
    Hol(mark("Vietnamese Women's Day"), S(20, 10), true, "phu nu viet nam"),
    Hol(mark("Halloween"), S(31, 10), true, "halloween"),
    Hol(mark("Teachers' Day"), S(20, 11), true, "nha giao|nha giao viet nam|teachers' day|teachers day"),
    Hol(mark("Army Day"), S(22, 12), false, "quan doi|quan doi nhan dan|thanh lap quan doi"),
    Hol(mark("Christmas"), S(25, 12), true, "noel|giang sinh|christmas|xmas"),
    Hol(mark("Christmas Eve"), S(24, 12), false, "dem giang sinh|dem noel|christmas eve"),
    Hol(mark("Mother's Day"), N(5, 0, 2, 0), false, "ngay cua me|mother's day|mothers day"),
    Hol(mark("Father's Day"), N(6, 0, 3, 0), false, "ngay cua cha|father's day|fathers day"),
    Hol(mark("Thanksgiving"), N(11, 4, 4, 0), false, "le ta on|thanksgiving"),
    Hol(mark("Black Friday"), N(11, 4, 4, 1), false, "black friday"),
    Hol(mark("Cyber Monday"), N(11, 4, 4, 4), false, "cyber monday"),
    Hol(mark("Easter"), Easter, false, "phuc sinh|le phuc sinh|easter"),
];

/// Ngày lễ dương lịch (loại có trong danh sách "sắp tới") rơi đúng ngày j.
pub fn solar_holiday(j: i64) -> Option<&'static str> {
    let t = from_jd(j);
    HOLIDAYS.iter().find(|h| h.2 && matches!(h.1, S(d, m) if (d, m) == (t.d, t.m))).map(|h| h.0)
}
fn easter(y: i32) -> i64 {
    let a = y % 19;
    let (b, c) = (y / 100, y % 100);
    let (d, e) = (b / 4, b % 4);
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    jd(Ymd::new(y, (n / 31) as u32, (n % 31 + 1) as u32))
}

/// Lần tới của ngày lễ, tính từ hôm nay (Tết vẫn tính trong 3 ngày đầu).
fn hol_next(h: &Hol, today: i64) -> Option<i64> {
    let on = |y| match h.1 {
        L(d, m) => lunar_jd(d, m, y),
        Vn(d, m) => lunar::day_of(d, m, y, Cal::Vn),
        Eve => lunar_jd(1, 1, y).map(|j| j - 1),
        S(d, m) => Some(jd(Ymd::new(y, m, d))),
        N(m, wd, n, add) => nth_wd(y, m, wd, n).map(|j| j + add),
        Easter => Some(easter(y)),
    };
    let y = if matches!(h.1, L(..) | Vn(..) | Eve) { lunar_of(today).y } else { from_jd(today).y };
    let grace = if matches!(h.1, L(1, 1)) { 3 } else { 0 };
    (y - 1..=y + 1).filter_map(on).find(|j| *j >= today - grace)
}

fn holiday(s: &str, today: i64) -> Option<D> {
    let find = |s: &str| HOLIDAYS.iter().find(|h| is(s, h.3));
    let h = find(s).or_else(|| pre(s, "ngay|le").and_then(find))?;
    Some(day(hol_next(h, today)?, tr(h.0).into()))
}

// ───────────────────────── Tiết khí ─────────────────────────

fn term_label(i: usize) -> String {
    lunar::term_label(i)
}
fn term_at(j: i64) -> usize {
    lunar::term_at(j, cal())
}
fn term_starting(j: i64) -> Option<usize> {
    lunar::term_starting(j, cal())
}
/// Ngày bắt đầu tiết i, từ ngày `from` trở đi.
fn term_day(from: i64, i: usize) -> Option<i64> {
    (from..from + 380).find(|j| term_starting(*j) == Some(i))
}
fn term_named(s: &str) -> Option<usize> {
    let s = pre(s, "tiet|tet").unwrap_or(s);
    let english = ["spring equinox|vernal equinox|march equinox", "summer solstice", "autumn equinox|fall equinox", "winter solstice"];
    lunar::TERMS.iter().position(|t| t.chars().map(fold_char).eq(s.chars())).or_else(|| english.iter().position(|e| is(s, e)).map(|i| i * 6))
}

// ───────────────────────── Câu hỏi riêng ─────────────────────────

/// Các câu hỏi không phải "một ngày": giờ hiện tại, unix, tuổi, năm nhuận, số tuần…
fn special(q: &str, now: &Now) -> Option<Answer> {
    [unix_time, clock, zodiac, leap, month_len, week_no, year_day, clock_shift, upcoming, term_now].iter().find_map(|f| f(q, now))
}

fn unix_time(q: &str, now: &Now) -> Option<Answer> {
    let today = now.today();
    if is(q, "unix|timestamp|epoch|unix time|unix now|timestamp now|unix timestamp|current timestamp|epoch now|now unix") {
        return Some(answer("unix".into(), now.unix.to_string(), format!("{}, {}", hm(now.minute()), long(today))));
    }
    let key = |s: &str| is(s, "unix|timestamp|epoch|ts");
    let n = match words(q)[..] {
        [k, n] | [n, k] | [k, "time", n] if key(k) => n,
        _ => return None,
    };
    if !(9..=13).contains(&n.len()) || !digits(n) {
        return None;
    }
    let t: i64 = n.parse().ok()?;
    let at = Now { unix: if n.len() == 13 { t / 1000 } else { t }, off_min: now.off_min, cal: now.cal };
    let j = at.today();
    Some(answer(format!("unix {}", at.unix), format!("{}, {}", hm(at.minute()), long(j)), format!("{} · {}", utc_label(now.off_min), rel(j - today))))
}

fn clock(q: &str, now: &Now) -> Option<Answer> {
    if !is(q, "bay gio|may gio|may gio roi|bay gio la may gio|bay gio may gio|gio hien tai|gio bay gio|now|time now|what time is it|current time") {
        return None;
    }
    let (today, raw) = (now.today(), hm(now.minute()));
    let display = format!("{raw}, {}", wd_name(today));
    Some(Answer { raw, ..answer(tr("Local time").into(), display, format!("{} · {}", long(today), fmt_lunar(today))) })
}

/// "1990 tuổi gì", "năm nay là năm con gì", "sinh năm 1995 bao nhiêu tuổi", "28/8/1995 bao nhiêu tuổi".
fn zodiac(q: &str, now: &Now) -> Option<Answer> {
    if !has(q, "tuoi|con gi|nam gi|can chi|con giap|zodiac|year of the|sinh nam|sinh ngay|how old|age") {
        return None;
    }
    let today = now.today();
    let t = from_jd(today);
    let w = words(q);
    // Ngày sinh đầy đủ: tính tuổi chính xác
    if let Some(b) = w.iter().filter(|x| x.contains(['/', '-', '.'])).find_map(|x| numeric(x, today, false, false)) {
        if b.j > today {
            return None;
        }
        let bt = from_jd(b.j);
        let age = t.y - bt.y - ((t.m, t.d) < (bt.m, bt.d)) as i32;
        let bday = |y: i32| jd(Ymd::new(y, bt.m, bt.d.min(days_in_month(y, bt.m))));
        let next = if bday(t.y) >= today { bday(t.y) } else { bday(t.y + 1) };
        let mut note = Vec::from_iter(ymd_span(b.j, today));
        note.extend([tf("Next birthday {}", &[&short(next)]), rel(next - today), year_animal(lunar_of(b.j).y, cal())]);
        return Some(answer(tf("Born {}", &[&short(b.j)]), age_label(age.max(0)), note.join(" · ")));
    }
    let y = w.iter().find_map(|x| year_token(x)).or_else(|| {
        let k = ["nam ngoai|nam truoc|last year", "nam nay|this year", "nam sau|nam toi|next year"];
        // Nhiều cụm cùng lúc: ưu tiên năm nay, rồi năm sau
        [1, 2, 0].into_iter().find(|i| has(q, k[*i])).map(|i| lunar_of(today).y + i as i32 - 1)
    })?;
    let mut note = vec![];
    if y < t.y {
        note.extend([age_label(t.y - y), tf("Lunar age {}", &[&(t.y - y + 1)])]);
    } else if y > t.y {
        note.push(tn((y - t.y) as usize, "in {} year", "in {} years"));
    }
    note.extend(lunar_jd(1, 1, y).map(|tet| format!("{}: {}", tr("Lunar New Year"), short(tet))));
    Some(answer(tf("Year {}", &[&y]), year_animal(y, cal()), note.join(" · ")))
}

fn leap_label(y: i32) -> String {
    tr(if is_leap(y) { "Leap year" } else { "Not a leap year" }).into()
}
fn leap(q: &str, now: &Now) -> Option<Answer> {
    if !has(q, "nhuan|leap") || q.contains('/') {
        return None;
    }
    let y = words(q).iter().find_map(|x| year_token(x)).unwrap_or(from_jd(now.today()).y);
    let lunar = match (1..=12).find(|m| from_lunar(Lunar { d: 1, m: *m, y, leap: true }, cal()).is_some()) {
        Some(m) => tf("Lunar leap month {}", &[&m]),
        None => tr("No lunar leap month").into(),
    };
    Some(answer(tf("Year {}", &[&y]), leap_label(y), format!("{} · {}", count(days_in_year(y), 'd'), lunar)))
}

/// "tháng 2 năm 2028 có bao nhiêu ngày", "tháng này có mấy ngày", "how many days in february".
fn month_len(q: &str, now: &Now) -> Option<Answer> {
    if !has(q, "bao nhieu ngay|may ngay|how many days|so ngay") || has(q, "den|toi|nua|until|till|con|from|since") {
        return None;
    }
    let t = from_jd(now.today());
    let w = words(q);
    let year = w.iter().find_map(|x| year_token(x));
    let in_year = |m| (year.unwrap_or(t.y), m);
    let month = w.windows(2).find_map(|p| near_month(p, t).or_else(|| if let ["thang", m] = p { month_num(m, false).map(in_year) } else { None }))
        .or_else(|| w.iter().find_map(|x| month_name(x)).map(in_year));
    if let Some((y, m)) = month {
        let (a, n) = (first(y, m), days_in_month(y, m) as i64);
        return Some(answer(tf("Month {}", &[&format!("{m}/{y}")]), count(n, 'd'), tf("{} to {}", &[&long(a), &long(a + n - 1)])));
    }
    let y = year.or_else(|| has(q, "nam nay|this year").then_some(t.y))?;
    Some(answer(tf("Year {}", &[&y]), count(days_in_year(y), 'd'), leap_label(y)))
}

/// Bỏ cụm hỏi `p` và các từ đệm, đọc phần còn lại thành ngày (trống là hôm nay).
fn day_left(q: &str, p: &str, fillers: &str, today: i64) -> Option<i64> {
    let rest = fillers.split('|').fold(swap(q, p, ""), |s, f| swap(&s, f, ""));
    if rest.is_empty() { Some(today) } else { date_expr(&rest, today, true).map(|d| d.j) }
}
fn iso_week(j: i64) -> (i32, i64) {
    let th = j - mon(j) + 3;
    let y = from_jd(th).y;
    (y, (th - first(y, 1)) / 7 + 1)
}

/// "tuần này là tuần thứ mấy", "week number", "tuần 10 năm 2027".
fn week_no(q: &str, now: &Now) -> Option<Answer> {
    let today = now.today();
    let range = |ws: i64| format!("{} – {}", short(ws), short(ws + 6));
    if let Some(p) = find(q, "la tuan thu bao nhieu|la tuan thu may|tuan thu bao nhieu|tuan thu may|tuan so may|tuan so bao nhieu|tuan bao nhieu|so tuan|week number|\
        which week|week of year|week of the year|what week|iso week") {
        let j = day_left(q, p, "trong nam|cua nam|nam nay|of the year|of year|is it|is|this week|tuan nay|hom nay|nay|la|today", today)?;
        let (y, n) = iso_week(j);
        return Some(answer(short(j), tf("Week {}", &[&n]), format!("{} · {y}", range(j - mon(j)))));
    }
    let (n, y) = match words(q)[..] {
        ["tuan" | "week", n] => (n, iso_week(today).0),
        ["tuan" | "week", n, y] | ["tuan" | "week", n, "nam", y] => (n, year_token(y)?),
        _ => return None,
    };
    let n = n.parse::<i64>().ok().filter(|n| (1..=53).contains(n))?;
    let j4 = first(y, 1) + 3;
    let ws = j4 - mon(j4) + (n - 1) * 7;
    (iso_week(ws).0 == y).then(|| answer(format!("{} {y}", tf("Week {}", &[&n])), range(ws), tf("{} to {}", &[&long(ws), &long(ws + 6)])))
}

/// "hôm nay là ngày thứ bao nhiêu trong năm", "day of year", "tiến độ năm".
fn year_day(q: &str, now: &Now) -> Option<Answer> {
    let p = find(q, "la ngay thu bao nhieu trong nam|la ngay thu may trong nam|ngay thu bao nhieu trong nam|ngay thu may trong nam|ngay thu bao nhieu cua nam|\
        ngay thu may cua nam|day of year|day of the year|bao nhieu phan tram nam|phan tram nam|tien do nam|year progress")?;
    let j = day_left(q, p, "hom nay|nay|today|is|la", now.today())?;
    let y = from_jd(j).y;
    let (n, total) = (j - first(y, 1) + 1, days_in_year(y));
    let pct = format!("{:.1}", n as f64 * 100.0 / total as f64);
    Some(answer(short(j), tf("Day {} of {}", &[&n, &total]), format!("{} · {}", tf("{}% of the year", &[&pct]), left(total - n))))
}

/// Khoảng thời gian bằng giờ/phút: "2 tiếng", "1h30", "90 phút", "1 tiếng rưỡi".
fn duration(s: &str) -> Option<i64> {
    let unit = |u: &str| group(u, "phut p min mins minute minutes m|gio tieng h hour hours hr hrs").map(|i| [1, 60][i]);
    let w = words(s);
    let (mut total, mut i) = (0i64, 0);
    while i < w.len() {
        // "1h30", "2h"
        if let Some((h, m)) = w[i].split_once('h').filter(|(h, m)| !h.is_empty() && digits(h) && digits(m)) {
            total += h.parse::<i64>().ok()? * 60 + if m.is_empty() { 0 } else { m.parse().ok()? };
            i += 1;
        } else if w[i] == "ruoi" && i > 0 {
            total += 30;
            i += 1;
        } else {
            let (n, u, used) = quantity(&w[i..], |u| unit(u).is_some())?;
            total += n * unit(u)?;
            i += used;
            // "1 tiếng rưỡi"; "phút rưỡi" thì bỏ qua
            if unit(u) == Some(1) && w.get(i) == Some(&"ruoi") {
                i += 1;
            }
        }
    }
    (1..=100_000).contains(&total).then_some(total)
}

/// "3 tiếng nữa", "in 90 minutes", "45 phút trước", "9h + 45 phút", "17:30 - 2 tiếng".
fn clock_shift(q: &str, now: &Now) -> Option<Answer> {
    let split = q.split_once(" + ").map(|p| (p, 1)).or_else(|| q.split_once(" - ").map(|p| (p, -1)));
    let (base, mut s, mut sign) = split.map_or((None, q, 0), |((a, b), k)| (Some(a), b, k));
    // Giờ gốc ghi rõ; None là tính từ bây giờ
    let base = match base.filter(|a| !is(a, "now|bay gio|gio")) {
        Some(a) => Some(whole_time(a)?),
        None => None,
    };
    if let Some(r) = pre(s, "in|sau|trong") {
        (s, sign) = (r, 1);
    }
    (s, sign) = direction(s, "nua|sau|later|from now|toi", "truoc|ago|before").unwrap_or((s, sign));
    if sign == 0 {
        return None;
    }
    let mins = duration(s)?;
    let target = base.unwrap_or(now.minute()) + sign * mins;
    let (day_off, raw) = (target.div_euclid(1440), hm(target));
    let expr = format!("{} {} {}", base.map_or(tr("Now").into(), hm), if sign > 0 { "+" } else { "−" }, dur_label(mins));
    if base.is_some() {
        return Some(answer(expr, raw, if day_off != 0 { off_day(day_off).into() } else { dur_label(mins) }));
    }
    let j = now.today() + day_off;
    let mut display = format!("{raw}, {}", wd_name(j));
    if day_off != 0 {
        display += &format!(" ({})", off_day(day_off));
    }
    Some(Answer { raw, expr, display, note: long(j) })
}

/// "ngày lễ sắp tới", "next holiday".
fn upcoming(q: &str, now: &Now) -> Option<Answer> {
    if !is(q, "ngay le|ngay le sap toi|le sap toi|ngay le tiep theo|ngay le gan nhat|ngay le sap den|sap toi co le gi|sap co le gi|cac ngay le|\
        lich nghi le|nghi le|ngay nghi le|upcoming holidays|next holiday|holidays|holiday|ngay le nam nay") {
        return None;
    }
    let today = now.today();
    let mut v: Vec<(i64, &str)> = HOLIDAYS.iter().filter(|h| h.2).filter_map(|h| Some((hol_next(h, today)?, h.0))).collect();
    v.sort();
    let (j, label) = *v.first()?;
    let mut note = vec![rel(j - today)];
    note.extend(v[1..].iter().take(3).map(|(j, l)| format!("{} {}", tr(l), short(*j))));
    Some(answer(tr("Upcoming holidays").into(), format!("{} · {}", tr(label), short(j)), note.join(" · ")))
}

/// "tiết khí hôm nay", "solar term".
fn term_now(q: &str, now: &Now) -> Option<Answer> {
    if !is(q, "tiet khi|tiet gi|tiet nay|tiet khi hom nay|hom nay tiet gi|hom nay la tiet gi|tiet hien tai|dang la tiet gi|solar term|solar terms|24 tiet khi") {
        return None;
    }
    let today = now.today();
    let cur = term_at(today + 1);
    let next = (cur + 1) % 24;
    let nj = term_day(today + 1, next)?;
    let note = format!("{} · {}", tf("Next {}", &[&format!("{} {}", lunar::TERMS[next], short(nj))]), rel(nj - today));
    Some(answer(tr("Solar terms").into(), term_label(cur), note))
}

// ───────────────────────── Giờ các nước ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Dst { No, Us, Eu, Au, Nz }
use Dst::*;

/// Tên hiển thị, độ lệch giờ chuẩn (phút), kiểu giờ mùa hè, các cách gọi.
struct City(&'static str, i32, Dst, &'static str);
static CITIES: &[City] = &[
    City("Hà Nội", 420, No, "ha noi|hanoi|hn|viet nam|vietnam"),
    City("TP.HCM", 420, No, "sai gon|saigon|hcm|tphcm|tp hcm|ho chi minh"),
    City("Bangkok", 420, No, "bangkok|thai lan|thailand"),
    City("Jakarta", 420, No, "jakarta|indonesia"),
    City("Singapore", 480, No, "singapore|sing"),
    City("Kuala Lumpur", 480, No, "kuala lumpur|malaysia"),
    City("Manila", 480, No, "manila|philippines"),
    City("Bắc Kinh", 480, No, "bac kinh|beijing|trung quoc|china"),
    City("Thượng Hải", 480, No, "thuong hai|shanghai"),
    City("Hồng Kông", 480, No, "hong kong|hongkong|hk"),
    City("Đài Bắc", 480, No, "dai bac|taipei|dai loan|taiwan"),
    City("Perth", 480, No, "perth"),
    City("Tokyo", 540, No, "tokyo|nhat ban|nhat|japan"),
    City("Osaka", 540, No, "osaka"),
    City("Seoul", 540, No, "seoul|han quoc|korea"),
    City("Brisbane", 600, No, "brisbane"),
    City("Sydney", 600, Au, "sydney|uc|australia"),
    City("Melbourne", 600, Au, "melbourne"),
    City("Auckland", 720, Nz, "auckland|new zealand"),
    City("New Delhi", 330, No, "new delhi|delhi|mumbai|an do|india"),
    City("Dubai", 240, No, "dubai|uae"),
    City("Moscow", 180, No, "moscow|matxcova|nga|russia"),
    City("Istanbul", 180, No, "istanbul|tho nhi ky|turkey"),
    City("London", 0, Eu, "london|luan don|anh|uk"),
    City("Paris", 60, Eu, "paris|phap|france"),
    City("Berlin", 60, Eu, "berlin|duc|germany"),
    City("Amsterdam", 60, Eu, "amsterdam|ha lan|netherlands"),
    City("Madrid", 60, Eu, "madrid|tay ban nha|spain"),
    City("Rome", 60, Eu, "rome|roma|italy"),
    City("Praha", 60, Eu, "praha|prague|czech"),
    City("Warsaw", 60, Eu, "warsaw|ba lan|poland"),
    City("New York", -300, Us, "new york|ny|nyc|washington|boston|miami|toronto|my|usa"),
    City("Chicago", -360, Us, "chicago|houston|dallas"),
    City("Denver", -420, Us, "denver"),
    City("Phoenix", -420, No, "phoenix"),
    City("Los Angeles", -480, Us, "los angeles|san francisco|sf|seattle|vancouver|california"),
    City("UTC", 0, No, "utc|gmt"),
];

/// Độ lệch (phút) của thành phố tại thời điểm Unix `t`.
fn offset_at(c: &City, t: i64) -> i32 {
    let y = from_jd(local_jd(t, c.1)).y;
    let s = c.1 as i64;
    // Đã qua Chủ nhật lần thứ n của tháng m, lúc `min` phút UTC
    let past = |m, n, min| nth_wd(y, m, 0, n).is_some_and(|j| t >= unix_at(from_jd(j), min));
    let on = match c.2 {
        No => false,
        Us => past(3, 2, 120 - s) && !past(11, 1, 60 - s),
        Eu => past(3, -1, 60) && !past(10, -1, 60),
        Au => past(10, 1, 120 - s) || !past(4, 1, 120 - s),
        Nz => past(9, -1, 120 - s) || !past(4, 1, 120 - s),
    };
    c.1 + if on { 60 } else { 0 }
}
fn utc_label(off: i32) -> String {
    let (s, a) = (if off < 0 { "−" } else { "+" }, off.abs());
    if a % 60 == 0 { format!("UTC{s}{}", a / 60) } else { format!("UTC{s}{}:{:02}", a / 60, a % 60) }
}

/// Tìm tên thành phố (dài nhất trước) theo nguyên từ. Trả về (vị trí từ, số từ, thành phố).
fn find_cities(words: &[&str]) -> Vec<(usize, usize, &'static City)> {
    let (mut out, mut i) = (vec![], 0);
    while i < words.len() {
        let rest = words[i..].join(" ") + " ";
        let names = CITIES.iter().flat_map(|c| c.3.split('|').map(move |n| (n, c)));
        let k = names.filter(|(n, _)| pre(&rest, n).is_some()).max_by_key(|(n, _)| n.len()).map_or(1, |(n, c)| {
            let k = n.split(' ').count();
            out.push((i, k, c));
            k
        });
        i += k;
    }
    out
}

fn zones(q: &str, now: &Now) -> Option<Answer> {
    let words = words(q);
    let cities = find_cities(&words);
    if cities.is_empty() || cities.len() > 2 {
        return None;
    }
    let mut taken = vec![false; words.len()];
    for (i, k, _) in &cities {
        taken[*i..i + k].fill(true);
    }
    let time = (0..words.len()).filter(|i| !taken[*i]).find_map(|i| parse_time(&words[i..]).map(|(m, used)| (i, m, used)));
    if let Some((i, _, used)) = time {
        taken[i..i + used].fill(true);
    }
    let (mut asked, mut to_city) = (false, false);
    for (n, w) in words.iter().enumerate().filter(|(n, _)| !taken[*n]) {
        if is(w, "gio|time|now|bay|may|hien|tai|current|what|is|it|mui|clock|local") {
            asked = true;
        } else if !is(w, "to|sang|->|in|o|at|luc|la") {
            return None;
        }
        to_city |= is(w, "to|sang|->") && cities[0].0 > n;
    }
    if time.is_none() && !asked {
        return None;
    }
    // Nguồn và đích; None là giờ máy
    let c = Some(cities[0].2);
    let (src, dst) = match cities.get(1) {
        Some(d) => (c, Some(d.2)),
        None if time.is_some() && !to_city => (c, None),
        None => (None, c),
    };
    let off_of = |s: Option<&City>, t: i64| s.map_or(now.off_min, |c| offset_at(c, t));
    let label_of = |s: Option<&City>| s.map_or(tr("Local time"), |c| c.0).to_string();
    let (t, expr) = match time {
        Some((_, m, _)) => {
            // Lấy ngày hôm nay ở nơi nguồn, giờ đã cho
            let guess = off_of(src, now.unix);
            let t = unix_at(from_jd(local_jd(now.unix, guess)), m - guess as i64);
            (t + (guess - off_of(src, t)) as i64 * 60, format!("{} {} → {}", hm(m), label_of(src), label_of(dst)))
        }
        None => (now.unix, tf("Time in {}", &[&label_of(dst)])),
    };
    let (so, off_min) = (off_of(src, t), off_of(dst, t));
    let there = Now { unix: t, off_min, cal: now.cal };
    let (raw, dj, sj) = (hm(there.minute()), there.today(), local_jd(t, so));
    let mut display = format!("{raw}, {}", wd_name(dj));
    if dj != sj {
        display += &format!(" ({})", off_day(dj - sj));
    }
    let diff = off_min - so;
    let dh = if diff % 60 == 0 { format!("{:+}", diff / 60) } else { format!("{:+.1}", diff as f64 / 60.0) };
    let note = format!("{} {} · {}", label_of(dst), utc_label(off_min), tf("{} h difference", &[&dh]));
    Some(Answer { raw, expr, display, note })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_basics() {
        assert_eq!(jd(Ymd::new(2000, 1, 1)), 2451545);
        assert_eq!(from_jd(2451545), Ymd::new(2000, 1, 1));
        assert_eq!(weekday(jd(Ymd::new(2026, 12, 23))), 3); // thứ Tư
        assert_eq!(local_jd(0, 0), jd(Ymd::new(1970, 1, 1)));
        for j in 2440000..2470000 {
            assert_eq!(jd(from_jd(j)), j);
        }
    }
    fn now() -> Now {
        // 23/12/2026 10:00 giờ Hà Nội
        Now { unix: unix_at(Ymd::new(2026, 12, 23), 3 * 60), off_min: 420, cal: Cal::Vn }
    }
    fn ask(q: &str) -> Option<Answer> {
        eval(q, &now())
    }
    #[test]
    fn queries() {
        assert_eq!(ask("hôm nay").unwrap().display, "Wednesday, Dec 23, 2026");
        assert!(ask("âm lịch").unwrap().note.contains("Bính Ngọ"));
        assert_eq!(ask("tết").unwrap().display, "Saturday, Feb 6, 2027");
        assert_eq!(ask("15/8 âm").unwrap().display, "Wednesday, Sep 15, 2027");
        assert_eq!(ask("2/9/2027").unwrap().display, "Thursday, Sep 2, 2027");
        assert_eq!(ask("2027-09-02").unwrap().display, "Thursday, Sep 2, 2027");
        assert_eq!(ask("30 ngày nữa").unwrap().display, "Friday, Jan 22, 2027");
        assert_eq!(ask("in 2 weeks").unwrap().display, "Wednesday, Jan 6, 2027");
        assert_eq!(ask("1/1/2027 + 1 tháng").unwrap().display, "Monday, Feb 1, 2027");
        assert_eq!(ask("100 ngày trước").unwrap().display, "Monday, Sep 14, 2026");
        assert_eq!(ask("từ 1/1/2027 đến 30/4/2027").unwrap().display, "119 days · 17 weeks 0 days");
        assert_eq!(ask("còn bao nhiêu ngày đến tết").unwrap().display, "45 days · 6 weeks 3 days");
        // Không giành câu của máy tính
        assert!(ask("15/8").is_none());
        assert!(ask("100 km to mi").is_none());
        assert!(ask("notepad").is_none());
        assert!(ask("30 ngày").is_none());
    }
    #[test]
    fn calendar_type_changes_answers() {
        let ask = |q: &str, cal| eval(q, &Now { cal, ..now() }).unwrap();
        // Tết 2030 ở Việt Nam sớm hơn Trung Quốc một ngày
        assert_eq!(ask("1/1/2030 âm", Cal::Vn).display, "Saturday, Feb 2, 2030");
        assert_eq!(ask("1/1/2030 âm", Cal::Cn).display, "Sunday, Feb 3, 2030");
        let d = |cal| ask("3/2/2030 sang âm", cal).display;
        assert_eq!(d(Cal::Vn), "2/1 lunar, Canh Tuất year");
        assert_eq!(d(Cal::Cn), "1/1 lunar, 庚戌 year (China)");
        assert!(ask("2023 con gì", Cal::Vn).display.contains("Cat") && ask("2023 con gì", Cal::Jp).display.contains("Rabbit"));
        // Giỗ Tổ là ngày lễ Việt Nam: chọn lịch nào cũng vậy
        let gt = |cal| eval("giỗ tổ", &Now { unix: unix_at(Ymd::new(2030, 1, 1), 0), off_min: 420, cal }).unwrap().display;
        assert_eq!(gt(Cal::Vn), gt(Cal::Cn));
    }
    #[test]
    fn lookup_reads_a_bare_date() {
        let at = |q: &str| lookup(q, &now()).map(|(j, l)| (from_jd(j), l));
        assert_eq!(at("15/8"), Some((Ymd::new(2026, 8, 15), false)));
        assert_eq!(at("15/8 âm"), Some((Ymd::new(2027, 9, 15), true)));
        assert_eq!(at("25/12/2026 sang âm"), Some((Ymd::new(2026, 12, 25), false)));
        assert_eq!(at("trung thu"), Some((Ymd::new(2027, 9, 15), false)));
        assert!(at("").is_none() && at("chrome").is_none() && at("31/2").is_none());
    }
    #[test]
    fn time_zones() {
        let a = ask("3pm tokyo to hanoi").unwrap();
        assert_eq!(a.raw, "13:00");
        assert_eq!(ask("giờ tokyo").unwrap().raw, "12:00");
        assert_eq!(ask("15:00 to london").unwrap().raw, "08:00");
        // New York giờ mùa đông UTC−5
        assert_eq!(ask("new york time").unwrap().raw, "22:00");
        assert!(ask("tokyo").is_none());
        assert!(ask("london bridge").is_none());
        // Giờ mùa hè châu Âu
        let summer = Now { unix: unix_at(Ymd::new(2026, 7, 1), 3 * 60), off_min: 420, cal: Cal::Vn };
        assert_eq!(eval("london time", &summer).unwrap().raw, "04:00");
        assert_eq!(parse_time(&["3:30pm"]), Some((15 * 60 + 30, 1)));
        assert_eq!(parse_time(&["9h"]), Some((9 * 60, 1)));
        assert_eq!(parse_time(&["7", "pm"]), Some((19 * 60, 2)));
        assert_eq!(parse_time(&["7"]), None);
    }

    /// In ra để soát bằng mắt: cargo test --lib dates::tests::dump -- --nocapture
    #[test]
    fn dump() {
        for q in [
            "thứ 6", "thứ 6 tuần sau", "chủ nhật này", "thứ 2 tới", "thứ 7 tuần trước", "next friday", "t6 tuần sau", "cuối tuần", "đầu tuần sau",
            "cuối tháng", "đầu tháng sau", "cuối năm", "cuối quý", "15 tháng 5", "15 tháng 5 năm 2027", "may 15", "15 may 2027", "mùng 1 tết", "mùng 3 tết",
            "mùng 1", "rằm", "rằm tháng 7", "mùng 10 tháng 3", "28 tết", "30 tết", "đông chí", "tiết lập xuân", "thanh minh", "tiết khí", "phật đản",
            "ngày của mẹ", "black friday", "easter", "ngày lễ sắp tới", "hôm kia", "ngày mai âm lịch", "hôm nay là ngày mấy âm", "25/12 sang âm",
            "thứ mấy", "hôm nay ngày bao nhiêu", "tết là thứ mấy", "tuần sau", "tháng sau", "năm ngoái", "hai tuần nữa", "1 tuần 3 ngày nữa", "sau 3 tháng",
            "còn bao nhiêu ngày đến cuối năm", "tết còn bao nhiêu ngày", "còn mấy ngày nữa đến thứ 6", "còn bao lâu đến 17h", "bao nhiêu ngày kể từ 1/1/2026",
            "1/1/2026 đến nay", "từ 8h đến 17h30", "9am to 5pm", "3 tiếng nữa", "45 phút trước", "1 tiếng rưỡi nữa", "9h + 45 phút", "in 90 minutes",
            "1990 tuổi gì", "năm nay là năm con gì", "28/8/1995 bao nhiêu tuổi", "2028 có nhuận không", "năm 2025 có tháng nhuận không",
            "tháng 2 năm 2028 có bao nhiêu ngày", "tháng này có mấy ngày", "tuần này là tuần thứ mấy", "tuần 10 năm 2027", "hôm nay là ngày thứ bao nhiêu trong năm",
            "unix 1798000000", "timestamp", "mấy giờ rồi", "bao nhiêu ngày làm việc đến tết", "5 ngày làm việc nữa", "thứ 2 đầu tiên của tháng 5",
            "chủ nhật cuối cùng tháng này", "last friday of next month", "days until christmas",
        ] {
            println!("{q:45} => {:?}", ask(q).map(|a| format!("{} | {} | {}", a.expr, a.display, a.note)));
        }
    }

    #[test]
    fn more_rules() {
        // Hôm nay: thứ Tư 23/12/2026 (rằm tháng 11 âm lịch Bính Ngọ)
        let d = |q: &str| ask(q).unwrap_or_else(|| panic!("không hiểu: {q}")).display;
        assert_eq!(d("thứ 6"), "Friday, Dec 25, 2026");
        assert_eq!(d("thứ 6 tuần sau"), "Friday, Jan 1, 2027");
        assert_eq!(d("thứ 2 tuần này"), "Monday, Dec 21, 2026");
        assert_eq!(d("thứ 4 tới"), "Wednesday, Dec 30, 2026");
        assert_eq!(d("thứ 4 trước"), "Wednesday, Dec 16, 2026");
        assert_eq!(d("chủ nhật"), "Sunday, Dec 27, 2026");
        assert_eq!(d("next monday"), "Monday, Dec 28, 2026");
        assert_eq!(d("cuối tuần"), "Saturday, Dec 26, 2026");
        assert_eq!(d("cuối tháng"), "Thursday, Dec 31, 2026");
        assert_eq!(d("đầu tháng sau"), "Friday, Jan 1, 2027");
        assert_eq!(d("cuối quý sau"), "Wednesday, Mar 31, 2027");
        assert_eq!(d("15 tháng 5 năm 2027"), "Saturday, May 15, 2027");
        assert_eq!(d("may 15 2027"), "Saturday, May 15, 2027");
        assert_eq!(d("mùng 1 tết"), "Saturday, Feb 6, 2027");
        assert_eq!(d("mùng 3 tết"), "Monday, Feb 8, 2027");
        assert_eq!(d("rằm tháng 8"), "Wednesday, Sep 15, 2027");
        assert_eq!(d("30 tết"), "Friday, Feb 5, 2027");
        assert_eq!(d("đông chí"), "Wednesday, Dec 22, 2027");
        assert_eq!(d("lập xuân"), "Thursday, Feb 4, 2027");
        assert_eq!(d("ngày của mẹ"), "Sunday, May 9, 2027");
        assert_eq!(d("easter"), "Sunday, Mar 28, 2027");
        assert_eq!(d("thứ 2 đầu tiên của tháng 5"), "Monday, May 4, 2026");
        assert_eq!(d("chủ nhật cuối cùng tháng này"), "Sunday, Dec 27, 2026");
        // Cộng trừ
        assert_eq!(d("tuần sau"), "Wednesday, Dec 30, 2026");
        assert_eq!(d("hai tuần nữa"), "Wednesday, Jan 6, 2027");
        assert_eq!(d("1 tuần 3 ngày nữa"), "Saturday, Jan 2, 2027");
        assert_eq!(d("năm ngoái"), "Tuesday, Dec 23, 2025");
        // Hỏi
        assert_eq!(d("thứ mấy"), "Wednesday, Dec 23, 2026");
        assert_eq!(d("tết là thứ mấy"), "Saturday, Feb 6, 2027");
        assert!(d("hôm nay là ngày mấy âm").starts_with("15/11"));
        assert!(d("25/12 sang âm").starts_with("17/11"));
        // Khoảng cách
        assert_eq!(d("còn bao nhiêu ngày đến cuối năm"), "8 days");
        assert_eq!(d("tết còn bao nhiêu ngày"), "45 days · 6 weeks 3 days");
        assert_eq!(d("1/1/2026 đến nay"), "356 days · 50 weeks 6 days");
        assert_eq!(d("từ 8h đến 17h30"), "9 hours 30 minutes");
        assert_eq!(d("còn bao lâu đến 17h"), "7 hours 0 minutes".replace(" 0 minutes", ""));
        assert_eq!(d("bao nhiêu ngày làm việc đến tết"), "33 working days");
        // Giờ
        assert_eq!(ask("3 tiếng nữa").unwrap().raw, "13:00");
        assert_eq!(ask("1 tiếng rưỡi nữa").unwrap().raw, "11:30");
        assert_eq!(ask("9h + 45 phút").unwrap().raw, "09:45");
        // Riêng
        assert!(d("1990 tuổi gì").starts_with("Canh Ngọ"));
        assert_eq!(d("28/8/1995 bao nhiêu tuổi"), "31 years old");
        assert_eq!(d("2028 có nhuận không"), "Leap year");
        assert!(ask("năm 2025 có tháng nhuận không").unwrap().note.contains("6"));
        assert_eq!(d("tháng 2 năm 2028 có bao nhiêu ngày"), "29 days");
        assert_eq!(d("tuần này là tuần thứ mấy"), "Week 52");
        assert_eq!(d("hôm nay là ngày thứ bao nhiêu trong năm"), "Day 357 of 365");
        assert_eq!(ask("unix 1798000000").unwrap().expr, "unix 1798000000");
        // Không giành câu khác
        for q in ["le", "time", "tuan", "thu", "mai", "nay", "notepad", "5 - 3", "3 + 4", "100 usd to vnd", "may", "t6", "30 phút", "thu sau"] {
            assert!(ask(q).is_none() || q == "thu sau", "{q} => {:?}", ask(q).map(|a| a.display));
        }
    }
}
