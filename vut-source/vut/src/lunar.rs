//! Âm lịch các nước: Việt Nam, Trung Quốc, Hàn Quốc, Nhật Bản.
//! Cùng một quy tắc (tháng bắt đầu ở ngày trăng non, Đông chí nằm trong tháng 11), khác nhau ở múi giờ,
//! nên có năm lệch nhau một ngày hoặc cả một tháng. Thuật toán thiên văn của Hồ Ngọc Đức.
use crate::{dates::{from_jd, jd, Ymd}, i18n::{code, mark, tf, tr}};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lunar { pub d: u32, pub m: u32, pub y: i32, pub leap: bool }

/// Loại lịch.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cal { #[default] Vn, Cn, Kr, Jp }

/// (loại, giá trị trong config.ini, tên hiển thị)
pub const CALS: [(Cal, &str, &str); 4] = [
    (Cal::Vn, "vn", mark("Vietnam")),
    (Cal::Cn, "cn", mark("China")),
    (Cal::Kr, "kr", mark("Korea")),
    (Cal::Jp, "jp", mark("Japan")),
];
/// Khoá trong config.ini.
pub const CONFIG: &str = "lunar";

impl Cal {
    /// Giá trị lạ hoặc trống: lịch Việt Nam.
    pub fn from_key(k: &str) -> Cal {
        CALS.iter().find(|c| c.1 == k).map_or(Cal::Vn, |c| c.0)
    }
    pub fn key(self) -> &'static str {
        CALS[self as usize].1
    }
    /// Tên nước bằng tiếng Anh, đưa qua `tr` khi hiển thị.
    pub fn name(self) -> &'static str {
        CALS[self as usize].2
    }
    pub fn next(self) -> Cal {
        CALS[(self as usize + 1) % CALS.len()].0
    }
    /// Múi giờ (giờ) dùng để xác định ngày. Trước 1929 Trung Quốc, trước 1912 Hàn Quốc dùng giờ khác: vài tháng có thể lệch một ngày.
    fn tz(self) -> f64 {
        match self { Cal::Vn => 7.0, Cal::Cn => 8.0, Cal::Kr | Cal::Jp => 9.0 }
    }
}

// ───────────────────────── Thiên văn ─────────────────────────

const SYNODIC: f64 = 29.530588853;
const K0: f64 = 2415021.076998695;

/// Trăng non rơi sau nửa đêm chưa tới một phút, sai số công thức đẩy về hôm trước: (loại lịch, ngày đúng).
/// 2/12/2005 ở Hàn, Nhật; 29/9/2057 ở Trung Quốc.
const MIDNIGHT: [(Cal, i64); 3] = [(Cal::Kr, 2453707), (Cal::Jp, 2453707), (Cal::Cn, 2472636)];

/// Ngày có trăng non thứ k.
fn new_moon_day(k: i64, c: Cal) -> i64 {
    let k = k as f64;
    let t = k / 1236.85;
    let (t2, t3, dr) = (t * t, t * t * t, PI / 180.0);
    let mean = 2415020.75933 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3 + 0.00033 * ((166.56 + 132.87 * t - 0.009173 * t2) * dr).sin();
    let m = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let mpr = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 2.0 * (21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3);
    let sum: f64 = [
        (0.1734 - 0.000393 * t, m), (0.0021, 2.0 * m), (-0.4068, mpr), (0.0161, 2.0 * mpr), (-0.0004, 3.0 * mpr), (0.0104, f), (-0.0051, m + mpr),
        (-0.0074, m - mpr), (0.0004, f + m), (-0.0004, f - m), (-0.0006, f + mpr), (0.0010, f - mpr), (0.0005, 2.0 * mpr + m),
    ].iter().map(|(a, x)| a * (x * dr).sin()).sum();
    let dt = if t < -11.0 {
        0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3
    } else {
        -0.000278 + 0.000265 * t + 0.000262 * t2
    };
    let at = mean + sum - dt + 0.5;
    let day = (at + c.tz() / 24.0).floor() as i64;
    day + MIDNIGHT.contains(&(c, day + 1)) as i64
}
fn sun_longitude(jdn: f64) -> f64 {
    let t = (jdn - 2451545.0) / 36525.0;
    let t2 = t * t;
    let dr = PI / 180.0;
    let m = 357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let l0 = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let mut dl = (1.914600 - 0.004817 * t - 0.000014 * t2) * (dr * m).sin();
    dl += (0.019993 - 0.000101 * t) * (dr * 2.0 * m).sin() + 0.000290 * (dr * 3.0 * m).sin();
    // Quang sai và chương động: thiếu thì tiết khí sớm tới 15 phút, đủ làm lệch tháng nhuận 2017 ở Hàn, Nhật
    dl -= 0.00569 + 0.00478 * ((125.04 - 1934.136 * t) * dr).sin();
    let l = (l0 + dl) * dr;
    l - PI * 2.0 * (l / (PI * 2.0)).floor()
}
fn day_start(j: i64, c: Cal) -> f64 {
    j as f64 - 0.5 - c.tz() / 24.0
}
/// Cung hoàng đạo (0..11) của mặt trời vào đầu ngày.
fn sun_sector(day: i64, c: Cal) -> i64 {
    (sun_longitude(day_start(day, c)) / PI * 6.0).floor() as i64
}
/// Ngày bắt đầu tháng 11 âm của năm dương y.
fn month11(y: i32, c: Cal) -> i64 {
    let k = ((jd(Ymd::new(y, 12, 31)) - 2415021) as f64 / SYNODIC).floor() as i64;
    let nm = new_moon_day(k, c);
    if sun_sector(nm, c) >= 9 { new_moon_day(k - 1, c) } else { nm }
}
/// Số thứ tự trăng non của ngày bắt đầu tháng 11.
fn moon_index(a11: i64) -> i64 {
    ((a11 as f64 - K0) / SYNODIC + 0.5).floor() as i64
}
/// Tháng nhuận là tháng thứ mấy sau tháng 11: tháng đầu tiên mặt trời không sang cung mới.
fn leap_offset(a11: i64, c: Cal) -> i64 {
    let arc = |i| sun_sector(new_moon_day(moon_index(a11) + i, c), c);
    let mut last = arc(1);
    for i in 2..14 {
        let next = arc(i);
        if next == last {
            return i - 1;
        }
        last = next;
    }
    13
}

// ───────────────────────── Đổi ngày ─────────────────────────

pub fn to_lunar(t: Ymd, c: Cal) -> Lunar {
    let day = jd(t);
    let k = ((day as f64 - K0) / SYNODIC).floor() as i64;
    let mut start = new_moon_day(k + 1, c);
    if start > day {
        start = new_moon_day(k, c);
    }
    let m11 = month11(t.y, c);
    let (y, a11, b11) = if m11 >= start { (t.y, month11(t.y - 1, c), m11) } else { (t.y + 1, m11, month11(t.y + 1, c)) };
    let diff = (start - a11).div_euclid(29);
    let lo = if b11 - a11 > 365 { leap_offset(a11, c) } else { i64::MAX };
    let mut m = diff + if diff >= lo { 10 } else { 11 };
    if m > 12 {
        m -= 12;
    }
    Lunar { d: (day - start + 1) as u32, m: m as u32, y: y - (m >= 11 && diff < 4) as i32, leap: diff == lo }
}

/// None nếu năm đó không có tháng nhuận như yêu cầu.
pub fn from_lunar(l: Lunar, c: Cal) -> Option<Ymd> {
    if !(1..=12).contains(&l.m) || !(1..=30).contains(&l.d) {
        return None;
    }
    let y = l.y - (l.m < 11) as i32;
    let (a11, b11) = (month11(y, c), month11(y + 1, c));
    let mut off = (l.m as i64 - 11).rem_euclid(12);
    if b11 - a11 > 365 {
        let lo = leap_offset(a11, c);
        if l.leap && l.m as i64 != (lo - 2).rem_euclid(12) {
            return None;
        }
        off += (l.leap || off >= lo) as i64;
    } else if l.leap {
        return None;
    }
    let r = from_jd(new_moon_day(moon_index(a11) + off, c) + l.d as i64 - 1);
    // Ngày 30 của tháng thiếu thì không có
    (to_lunar(r, c).m == l.m).then_some(r)
}
/// JDN của ngày d tháng m (không nhuận) năm âm lịch y.
pub fn day_of(d: u32, m: u32, y: i32, c: Cal) -> Option<i64> {
    from_lunar(Lunar { d, m, y, leap: false }, c).map(jd)
}

// ───────────────────────── Tên gọi ─────────────────────────

const CAN: [&str; 10] = ["Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý"];
const CHI: [&str; 12] = ["Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"];
const HAN: (&str, &str) = ("甲乙丙丁戊己庚辛壬癸", "子丑寅卯辰巳午未申酉戌亥");
const HANGUL: (&str, &str) = ("갑을병정무기경신임계", "자축인묘진사오미신유술해");
const ANIMALS: [&str; 12] = [
    mark("Rat"), mark("Ox"), mark("Tiger"), mark("Cat"), mark("Dragon"), mark("Snake"), mark("Horse"), mark("Goat"), mark("Monkey"), mark("Rooster"), mark("Dog"), mark("Pig"),
];

/// Can chi: "Bính Ngọ"; lịch nước khác kèm chữ của nước đó: "Bính Ngọ 丙午" (giao diện tiếng Anh: "丙午").
fn can_chi(can: i64, chi: i64, c: Cal) -> String {
    let (can, chi) = (can.rem_euclid(10) as usize, chi.rem_euclid(12) as usize);
    let vi = format!("{} {}", CAN[can], CHI[chi]);
    let (a, b) = match c { Cal::Vn => return vi, Cal::Kr => HANGUL, _ => HAN };
    let own: String = a.chars().nth(can).into_iter().chain(b.chars().nth(chi)).collect();
    if code() == "vi" { format!("{vi} {own}") } else { own }
}
pub fn year_name(y: i32, c: Cal) -> String {
    can_chi(y as i64 + 6, y as i64 + 8, c)
}
pub fn day_name(j: i64, c: Cal) -> String {
    can_chi(j + 9, j + 1, c)
}
/// Con giáp của năm âm lịch: Mão là Mèo ở Việt Nam, Thỏ ở các nước khác; Hợi ở Nhật là Lợn rừng.
pub fn animal(y: i32, c: Cal) -> &'static str {
    match ((y + 8).rem_euclid(12), c) {
        (3, Cal::Cn | Cal::Kr | Cal::Jp) => mark("Rabbit"),
        (11, Cal::Jp) => mark("Boar"),
        (i, _) => ANIMALS[i as usize],
    }
}
/// "Bính Ngọ · Năm con Ngựa".
pub fn year_animal(y: i32, c: Cal) -> String {
    format!("{} · {}", year_name(y, c), tf("Year of the {}", &[&tr(animal(y, c))]))
}
/// "17/11", "1/6 (nhuận)".
pub fn day_month(l: Lunar) -> String {
    format!("{}/{}{}", l.d, l.m, if l.leap { tr(" (leap)") } else { "" })
}
/// "17/11 âm lịch, năm Bính Ngọ".
pub fn label(j: i64, c: Cal) -> String {
    let l = to_lunar(from_jd(j), c);
    tf("{} lunar, {} year", &[&day_month(l), &year_name(l.y, c)])
}

// ───────────────────────── Tiết khí ─────────────────────────

/// Theo kinh độ mặt trời: mục i bắt đầu ở i × 15°.
pub const TERMS: [&str; 24] = [
    "Xuân phân", "Thanh minh", "Cốc vũ", "Lập hạ", "Tiểu mãn", "Mang chủng", "Hạ chí", "Tiểu thử", "Đại thử", "Lập thu", "Xử thử", "Bạch lộ",
    "Thu phân", "Hàn lộ", "Sương giáng", "Lập đông", "Tiểu tuyết", "Đại tuyết", "Đông chí", "Tiểu hàn", "Đại hàn", "Lập xuân", "Vũ thủy", "Kinh trập",
];
pub fn term_label(i: usize) -> String {
    tf("Solar term {}", &[&TERMS[i]])
}
/// Mục tiết khí mà mặt trời đang ở, đầu ngày j.
pub fn term_at(j: i64, c: Cal) -> usize {
    (sun_longitude(day_start(j, c)).to_degrees() / 15.0).floor() as usize % 24
}
/// Tiết khí bắt đầu trong ngày j (nếu có).
pub fn term_starting(j: i64, c: Cal) -> Option<usize> {
    let b = term_at(j + 1, c);
    (term_at(j, c) != b).then_some(b)
}

// ───────────────────────── Ngày lễ ─────────────────────────

/// Tên, ngày, tháng âm. Ngày 0 là hôm trước mùng 1 (giao thừa).
type Fest = (&'static str, u32, u32);
/// Theo thứ tự của `CALS`.
static FESTIVALS: [&[Fest]; 4] = [
    &[ // Vn
        (mark("Lunar New Year"), 1, 1), (mark("Lantern Festival"), 15, 1), (mark("Cold Food Festival"), 3, 3), (mark("Hung Kings' Festival"), 10, 3),
        (mark("Buddha's Birthday"), 15, 4), (mark("Doan Ngo Festival"), 5, 5), (mark("Vu Lan"), 15, 7), (mark("Mid-Autumn Festival"), 15, 8),
        (mark("Kitchen Gods' Day"), 23, 12), (mark("Lunar New Year's Eve"), 0, 1),
    ],
    &[ // Cn
        (mark("Spring Festival"), 1, 1), (mark("Lantern Festival"), 15, 1), (mark("Dragon Head Festival"), 2, 2), (mark("Dragon Boat Festival"), 5, 5),
        (mark("Qixi Festival"), 7, 7), (mark("Ghost Festival"), 15, 7), (mark("Mid-Autumn Festival"), 15, 8), (mark("Double Ninth Festival"), 9, 9),
        (mark("Laba Festival"), 8, 12), (mark("Little New Year"), 23, 12), (mark("Lunar New Year's Eve"), 0, 1),
    ],
    &[ // Kr
        (mark("Seollal (Korean New Year)"), 1, 1), (mark("Daeboreum (first full moon)"), 15, 1), (mark("Buddha's Birthday"), 8, 4), (mark("Dano Festival"), 5, 5),
        (mark("Chilseok Festival"), 7, 7), (mark("Chuseok (harvest festival)"), 15, 8),
    ],
    &[ // Jp
        (mark("Lunar New Year (old calendar)"), 1, 1), (mark("Tanabata (old calendar)"), 7, 7), (mark("Obon (old calendar)"), 15, 7),
        (mark("Tsukimi (moon viewing)"), 15, 8), (mark("Jusanya (13th night)"), 13, 9),
    ],
];
/// Ngày lễ âm lịch trong một năm tới tính từ ngày `from`, gần nhất trước: (JDN, tên).
pub fn upcoming(from: i64, c: Cal) -> Vec<(i64, &'static str)> {
    let y = to_lunar(from_jd(from), c).y;
    let mut v: Vec<_> = FESTIVALS[c as usize].iter().filter_map(|&(name, d, m)| {
        let on = |y| day_of(d.max(1), m, y, c).map(|j| j - (d == 0) as i64);
        (y..=y + 1).filter_map(on).find(|j| *j >= from).map(|j| (j, name))
    }).collect();
    v.sort();
    v
}
/// Ngày lễ âm lịch rơi đúng ngày j.
pub fn festival_on(j: i64, c: Cal) -> Option<&'static str> {
    let (l, next) = (to_lunar(from_jd(j), c), to_lunar(from_jd(j + 1), c));
    let eve = (next.d, next.m, next.leap) == (1, 1, false);
    FESTIVALS[c as usize].iter().find(|f| if f.1 == 0 { eve } else { !l.leap && (l.d, l.m) == (f.1, f.2) }).map(|f| f.0)
}
/// Mùng 1 và rằm gần nhất từ ngày `from`: (JDN, có phải rằm).
pub fn moon_days(from: i64, c: Cal) -> Vec<(i64, bool)> {
    (from..from + 31).filter_map(|j| match to_lunar(from_jd(j), c).d { 1 => Some((j, false)), 15 => Some((j, true)), _ => None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lunar(y: i32, m: u32, d: u32, c: Cal) -> (u32, u32, i32, bool) {
        let l = to_lunar(Ymd::new(y, m, d), c);
        (l.d, l.m, l.y, l.leap)
    }
    fn date(s: &str) -> i64 {
        let v: Vec<i32> = s.split('-').map(|x| x.parse().unwrap()).collect();
        jd(Ymd::new(v[0], v[1] as u32, v[2] as u32))
    }
    #[test]
    fn vietnam_known_dates() {
        let v = |y, m, d| lunar(y, m, d, Cal::Vn);
        // Mùng 1 Tết
        assert_eq!(v(2024, 2, 10), (1, 1, 2024, false));
        assert_eq!(v(2025, 1, 29), (1, 1, 2025, false));
        assert_eq!(v(2026, 2, 17), (1, 1, 2026, false));
        assert_eq!(v(2027, 2, 6), (1, 1, 2027, false));
        // Trung thu 2026, tháng 6 nhuận năm 2025
        assert_eq!(v(2026, 9, 25), (15, 8, 2026, false));
        assert_eq!(v(2025, 7, 25), (1, 6, 2025, true));
    }
    #[test]
    fn calendars_differ_where_they_should() {
        let tet = |y, c| from_jd(day_of(1, 1, y, c).unwrap());
        // Năm 1985 Tết Việt Nam trước Trung Quốc một tháng; 2007 và 2030 trước một ngày
        assert_eq!((tet(1985, Cal::Vn), tet(1985, Cal::Cn)), (Ymd::new(1985, 1, 21), Ymd::new(1985, 2, 20)));
        assert_eq!((tet(2007, Cal::Vn), tet(2007, Cal::Cn)), (Ymd::new(2007, 2, 17), Ymd::new(2007, 2, 18)));
        assert_eq!((tet(2030, Cal::Vn), tet(2030, Cal::Cn)), (Ymd::new(2030, 2, 2), Ymd::new(2030, 2, 3)));
        // Seollal 2028 sau Trung Quốc một ngày
        assert_eq!((tet(2028, Cal::Cn), tet(2028, Cal::Kr)), (Ymd::new(2028, 1, 26), Ymd::new(2028, 1, 27)));
        // 2017: Trung Quốc nhuận tháng 6, Hàn Quốc nhuận tháng 5
        let leap = |c| (1..=12).find(|m| from_lunar(Lunar { d: 1, m: *m, y: 2017, leap: true }, c).is_some());
        assert_eq!((leap(Cal::Vn), leap(Cal::Cn), leap(Cal::Kr)), (Some(6), Some(6), Some(5)));
    }
    #[test]
    fn matches_reference_tables() {
        let (mut years, mut wrong) = (0, vec![]);
        for l in include_str!("../testdata/lunar.txt").lines().filter(|l| !l.starts_with('#')) {
            let p: Vec<&str> = l.split(' ').collect();
            let (c, y, lm) = (Cal::from_key(p[0]), p[1].parse().unwrap(), p[3].parse::<u32>().unwrap());
            let (mut j, mut m, mut leap) = (date(p[2]), 1, false);
            for len in p[4].chars().map(|x| 29 + (x == '1') as i64).chain([0]) {
                if to_lunar(from_jd(j), c) != (Lunar { d: 1, m, y, leap }) {
                    wrong.push((p[0], y, m));
                }
                j += len;
                if m == lm && !leap { leap = true; } else { (m, leap) = (m + 1, false); }
            }
            years += 1;
        }
        assert_eq!(years, 401);
        // 1962 ở Nhật: bảng .NET sai, trăng non (có nhật thực) là 31/7. 2089: trăng non sát nửa đêm, chưa biết chắc.
        assert_eq!(wrong, [("cn", 2089, 8), ("jp", 1962, 7)]);
    }
    #[test]
    fn roundtrip() {
        for (c, ..) in CALS {
            for j in (jd(Ymd::new(1990, 1, 1))..jd(Ymd::new(2040, 1, 1))).step_by(3) {
                let (t, l) = (from_jd(j), to_lunar(from_jd(j), c));
                assert_eq!(from_lunar(l, c), Some(t), "{c:?} {t:?} {l:?}");
            }
        }
        assert_eq!(from_lunar(Lunar { d: 1, m: 6, y: 2025, leap: true }, Cal::Vn), Some(Ymd::new(2025, 7, 25)));
        assert_eq!(from_lunar(Lunar { d: 1, m: 5, y: 2025, leap: true }, Cal::Vn), None);
    }
    #[test]
    fn names() {
        assert_eq!(year_name(2026, Cal::Vn), "Bính Ngọ");
        assert_eq!(year_name(2027, Cal::Vn), "Đinh Mùi");
        assert_eq!(year_name(2026, Cal::Cn), "丙午");
        assert_eq!(year_name(2026, Cal::Kr), "병오");
        assert_eq!((animal(2023, Cal::Vn), animal(2023, Cal::Cn), animal(2031, Cal::Kr), animal(2031, Cal::Jp)), ("Cat", "Rabbit", "Pig", "Boar"));
        for (i, (c, key, _)) in CALS.into_iter().enumerate() {
            assert_eq!((c as usize, c.key(), Cal::from_key(key)), (i, key, c));
        }
        assert_eq!((Cal::from_key(""), Cal::from_key("xx"), Cal::Jp.next()), (Cal::Vn, Cal::Vn, Cal::Vn));
    }
    #[test]
    fn terms() {
        // Sương giáng 2019: 23/10 17:20 UTC, tức 24/10 ở Việt Nam và Trung Quốc. Đông chí 2026: 21/12 20:50 UTC
        assert_eq!(term_starting(date("2019-10-24"), Cal::Vn), Some(14));
        assert_eq!(term_starting(date("2026-12-22"), Cal::Vn), Some(18));
    }
    #[test]
    fn upcoming_festivals() {
        let from = date("2026-12-25");
        for (c, ..) in CALS {
            let v = upcoming(from, c);
            assert_eq!(v.len(), FESTIVALS[c as usize].len(), "{c:?}");
            assert!(v.windows(2).all(|w| w[0].0 <= w[1].0) && v.iter().all(|x| (from..from + 390).contains(&x.0)), "{c:?} {v:?}");
        }
        let find = |c, n| upcoming(from, c).into_iter().find(|x| x.1 == n).unwrap().0;
        assert_eq!(find(Cal::Vn, "Lunar New Year"), date("2027-02-06"));
        assert_eq!(find(Cal::Vn, "Lunar New Year's Eve"), date("2027-02-05"));
        assert_eq!(find(Cal::Kr, "Chuseok (harvest festival)"), date("2027-09-15"));
        // Tra ngược theo ngày: khớp với danh sách ở mọi lịch
        for (c, ..) in CALS {
            for (j, n) in upcoming(from, c) {
                assert_eq!(festival_on(j, c), Some(n), "{c:?}");
            }
            assert_eq!(festival_on(from, c), None);
        }
        // Đúng ngày lễ thì vẫn là hôm đó, không nhảy sang năm sau
        assert_eq!(upcoming(date("2027-02-06"), Cal::Vn)[0], (date("2027-02-06"), "Lunar New Year"));
        assert_eq!(upcoming(date("2027-02-05"), Cal::Vn)[0], (date("2027-02-05"), "Lunar New Year's Eve"));
        // 25/12/2026 là 17/11: tới là mùng 1 và rằm tháng Chạp
        assert_eq!(moon_days(from, Cal::Vn), [(date("2027-01-08"), false), (date("2027-01-22"), true)]);
    }
}
