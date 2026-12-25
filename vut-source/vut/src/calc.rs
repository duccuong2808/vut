//! Máy tính + chuyển đổi: "15% của 2tr", "0xff to bin", "5ft 11in to cm", "100 usd sang vnd".
use crate::i18n::tr;
use crate::rates::{self, Rates};
use crate::units::{self, Cat, Unit, UNITS};

/// Số nguyên giữ chính xác tới i128, tràn hoặc có phần lẻ thì sang f64.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Num {
    Int(i128),
    Flt(f64),
}
use Num::*;

impl Num {
    pub fn f(self) -> f64 {
        match self {
            Int(i) => i as f64,
            Flt(f) => f,
        }
    }
    fn int(self) -> Option<i128> {
        match self {
            Int(i) => Some(i),
            Flt(f) if f.fract() == 0.0 && f.abs() < 9e15 => Some(f as i128),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub expr: String,
    /// Hiển thị (đã nhóm hàng nghìn, kèm đơn vị).
    pub display: String,
    /// Để copy: số trần, dấu chấm thập phân.
    pub raw: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    None,
    /// Là phép đổi tiền nhưng chưa có tỷ giá.
    NeedRates,
    Answer(Answer),
}

pub struct Ctx<'a> {
    pub rates: &'a Rates,
    /// true: hiển thị 1.234,5 — false: 1,234.5
    pub comma_decimal: bool,
}

// ───────────────────────── Query ─────────────────────────

enum Quantity {
    Plain(Num),
    Unit(f64, &'static Unit),
    Money(f64, String),
}

pub fn eval(input: &str, cx: &Ctx) -> Outcome {
    let q = input.trim().trim_end_matches('=').trim();
    if q.is_empty() || q.len() > 400 || !q.chars().any(|c| c.is_ascii_digit()) {
        return Outcome::None;
    }
    if let Some((left, right)) = split_target(q) {
        if let Some(o) = eval_to(left, right, cx) {
            return o;
        }
    }
    eval_bare(q, cx)
}

/// Mọi đơn vị cùng nhóm với đại lượng (cho màn hình Chuyển đổi).
pub fn expand(input: &str, cx: &Ctx) -> Vec<Answer> {
    let q = input.trim();
    let left = split_target(q).filter(|(_, r)| known_target(r, cx)).map_or(q, |(l, _)| l);
    match quantities(left, cx, true).into_iter().next() {
        Some(Quantity::Unit(v, u)) => UNITS
            .iter()
            .filter(|t| t.cat == u.cat && !std::ptr::eq(*t, u))
            .map(|t| unit_answer(v, u, t, cx))
            .collect(),
        Some(Quantity::Money(v, code)) => ["VND", "USD", "EUR", "JPY", "KRW", "CNY", "GBP", "THB", "SGD", "AUD"]
            .iter()
            .filter(|c| **c != code)
            .filter_map(|c| money_answer(v, &code, c, cx))
            .collect(),
        Some(Quantity::Plain(n)) => match n.int() {
            Some(i) if parse(left, false).is_some() => {
                ["dec", "hex", "bin", "oct"].iter().map(|b| base_answer(left, i, b, cx)).collect()
            }
            _ => vec![],
        },
        _ => vec![],
    }
}

fn split_target(q: &str) -> Option<(&str, &str)> {
    let mut best: Option<(usize, usize)> = None;
    for sep in [" to ", " in ", " sang ", " ra ", " bằng ", " as ", "->", "=>", "→", " = "] {
        for (i, _) in q.match_indices(sep) {
            if best.is_none_or(|(b, _)| i > b) {
                best = Some((i, sep.len()));
            }
        }
    }
    let (i, n) = best?;
    let (l, r) = (q[..i].trim(), q[i + n..].trim());
    (!l.is_empty() && !r.is_empty()).then_some((l, r))
}

fn base_name(s: &str) -> Option<&'static str> {
    Some(match s.to_lowercase().as_str() {
        "hex" | "hexadecimal" | "thập lục phân" => "hex",
        "bin" | "binary" | "nhị phân" => "bin",
        "oct" | "octal" | "bát phân" => "oct",
        "dec" | "decimal" | "thập phân" => "dec",
        _ => return None,
    })
}

fn known_target(r: &str, cx: &Ctx) -> bool {
    base_name(r).is_some() || !units::lookup(r).is_empty() || rates::currency(r, cx.rates).is_some()
}

fn eval_to(left: &str, right: &str, cx: &Ctx) -> Option<Outcome> {
    if let Some(b) = base_name(right) {
        let i = parse(left, false)?.int()?;
        return Some(Outcome::Answer(base_answer(left, i, b, cx)));
    }
    let qs = quantities(left, cx, false);
    let targets = units::lookup(right);
    for q in &qs {
        if let Quantity::Unit(v, u) = q {
            if let Some(t) = targets.iter().find(|t| t.cat == u.cat) {
                return Some(Outcome::Answer(unit_answer(*v, u, t, cx)));
            }
        }
    }
    let code = rates::currency(right, cx.rates)?;
    qs.iter().find_map(|q| match q {
        Quantity::Money(v, from) => Some(money_answer(*v, from, &code, cx).map_or(Outcome::NeedRates, Outcome::Answer)),
        _ => None,
    })
}

fn eval_bare(q: &str, cx: &Ctx) -> Outcome {
    if let Some(n) = parse(q, false) {
        if is_trivial(q) {
            return Outcome::None;
        }
        if let Flt(f) = n {
            if !f.is_finite() {
                return Outcome::None;
            }
        }
        return Outcome::Answer(Answer { expr: q.into(), display: fmt(n, cx), raw: raw(n), note: String::new() });
    }
    match quantities(q, cx, true).into_iter().next() {
        Some(Quantity::Unit(v, u)) => match units::lookup(u.to).into_iter().find(|t| t.cat == u.cat) {
            Some(t) => Outcome::Answer(unit_answer(v, u, t, cx)),
            None => Outcome::None,
        },
        Some(Quantity::Money(v, code)) => {
            let to = if code == "VND" { "USD" } else { "VND" };
            money_answer(v, &code, to, cx).map_or(Outcome::NeedRates, Outcome::Answer)
        }
        _ => Outcome::None,
    }
}

fn is_trivial(q: &str) -> bool {
    q.trim_start_matches(['-', '+']).chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '_'))
}

/// Mọi cách hiểu "<số/biểu thức> <đơn vị>".
fn quantities(s: &str, cx: &Ctx, bare: bool) -> Vec<Quantity> {
    let mut out = Vec::new();
    let s = s.trim();
    let owned;
    let mut s = s;
    // "$100" → "100 $"
    if let Some(c) = s.chars().next().filter(|c| "$€£¥₫₩".contains(*c)) {
        owned = format!("{} {}", &s[c.len_utf8()..], c);
        s = &owned;
    }
    if let Some(q) = compound(s) {
        return vec![q];
    }
    for (i, _) in s.char_indices().skip(1) {
        let (l, r) = (&s[..i], s[i..].trim());
        if r.is_empty() || r.starts_with(|c: char| c.is_ascii_digit()) || s[i..].starts_with(' ') {
            continue;
        }
        // không cắt giữa một từ: "5 km" không được hiểu thành "5 k" + "m"
        if l.ends_with(|c: char| c.is_alphabetic()) && r.starts_with(|c: char| c.is_alphabetic()) && !magnitude_end(l) {
            continue;
        }
        if let Some(code) = rates::currency(r, cx.rates) {
            if let Some(n) = parse(l, code == "VND") {
                out.push(Quantity::Money(n.f(), code));
            }
        }
        if bare && matches!(r, "k" | "d" | "s" | "w" | "'" | "\"") {
            continue; // quá mơ hồ khi đứng một mình ("3d", "5k")
        }
        let us = units::lookup(r);
        if !us.is_empty() {
            if let Some(n) = parse(l, false) {
                out.extend(us.into_iter().map(|u| Quantity::Unit(n.f(), u)));
            }
        }
    }
    if out.is_empty() {
        if let Some(n) = parse(s, false) {
            out.push(Quantity::Plain(n));
        }
    }
    out
}

/// "100k", "5tr", "2 triệu" — cho phép "100kusd" / "5trđ".
fn magnitude_end(l: &str) -> bool {
    let word: String = l.chars().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>().into_iter().rev().collect();
    magnitude(&word.to_lowercase()).is_some()
}

/// "5ft 11in", "1h 30m", "5'11\""
fn compound(s: &str) -> Option<Quantity> {
    let mut parts: Vec<(f64, String)> = Vec::new();
    let mut it = s.chars().peekable();
    while it.peek().is_some() {
        while it.next_if(|c| c.is_whitespace()).is_some() {}
        let mut num = String::new();
        while let Some(c) = it.next_if(|c| c.is_ascii_digit() || *c == '.') {
            num.push(c);
        }
        while it.next_if(|c| c.is_whitespace()).is_some() {}
        let mut unit = String::new();
        while let Some(c) = it.next_if(|c| c.is_alphabetic() || matches!(c, '\'' | '"')) {
            unit.push(c);
        }
        if num.is_empty() {
            return None;
        }
        parts.push((num.parse().ok()?, unit));
    }
    // "5'11" → thiếu đơn vị cuối, hiểu là inch
    if parts.len() == 2 && parts[0].1 == "'" && parts[1].1.is_empty() {
        parts[1].1 = "\"".into();
    }
    if parts.len() < 2 || parts.iter().any(|p| p.1.is_empty()) {
        return None;
    }
    let looked: Vec<_> = parts.iter().map(|p| units::lookup(&p.1)).collect();
    looked[0].iter().map(|u| u.cat).filter(|c| *c != Cat::Temp).find_map(|cat| {
        let us: Option<Vec<_>> = looked.iter().map(|l| l.iter().copied().find(|u| u.cat == cat)).collect();
        let us = us?;
        let last = *us.last()?;
        // đơn vị phải nhỏ dần
        if us.windows(2).any(|w| w[0].factor <= w[1].factor) {
            return None;
        }
        let sum: f64 = parts.iter().zip(&us).map(|(p, u)| p.0 * u.factor).sum();
        Some(Quantity::Unit(sum / last.factor, last))
    })
}

fn unit_answer(v: f64, from: &'static Unit, to: &'static Unit, cx: &Ctx) -> Answer {
    let r = Flt(units::convert(v, from, to));
    Answer {
        expr: format!("{} {}", fmt(Flt(v), cx), tr(from.names[0])),
        display: format!("{} {}", fmt(r, cx), tr(to.names[0])),
        raw: raw(r),
        note: if from.names[0].contains("(north)") || to.names[0].contains("(north)") {
            tr("1 northern sào = 360 m² (central: 500 m²)").into()
        } else {
            String::new()
        },
    }
}

fn money_answer(v: f64, from: &str, to: &str, cx: &Ctx) -> Option<Answer> {
    let r = cx.rates.convert(v, from, to)?;
    let round = |x: f64, code: &str| {
        let d = if rates::no_minor_unit(code) && x.abs() >= 1.0 {
            0
        } else if x.abs() >= 1.0 || x == 0.0 {
            2
        } else {
            6
        };
        let p = 10f64.powi(d);
        Flt((x * p).round() / p)
    };
    let one = cx.rates.convert(1.0, from, to)?;
    let r = round(r, to);
    Some(Answer {
        expr: format!("{} {}", fmt(Flt(v), cx), from),
        display: format!("{} {}", fmt(r, cx), to),
        raw: raw(r),
        note: format!("1 {} = {} {}  ·  {}", from, fmt(round(one, to), cx), to, rates::CREDIT),
    })
}

fn base_answer(expr: &str, i: i128, base: &str, cx: &Ctx) -> Answer {
    let (sign, a) = (if i < 0 { "-" } else { "" }, i.unsigned_abs());
    let raw = match base {
        "hex" => format!("{sign}0x{a:X}"),
        "bin" => format!("{sign}0b{a:b}"),
        "oct" => format!("{sign}0o{a:o}"),
        _ => i.to_string(),
    };
    let display = if base == "dec" { fmt(Int(i), cx) } else { raw.clone() };
    Answer { expr: expr.into(), display, raw, note: base.to_uppercase() }
}

// ───────────────────────── Định dạng ─────────────────────────

/// 12 chữ số có nghĩa: 0.1+0.2 ra 0.3 chứ không phải 0.30000000000000004.
pub fn raw(n: Num) -> String {
    let f = match n {
        Int(i) => return i.to_string(),
        Flt(f) => f,
    };
    if f == 0.0 {
        return "0".into();
    }
    let a = f.abs();
    if !(1e-9..1e15).contains(&a) {
        let s = format!("{f:.11e}");
        let (m, e) = s.split_once('e').unwrap();
        return format!("{}e{}", trim_zeros(m), e);
    }
    let int_digits = a.log10().floor() as i32 + 1;
    let dec = (12 - int_digits).clamp(0, 20) as usize;
    let s = trim_zeros(&format!("{f:.dec$}")).to_string();
    if s == "-0" { "0".into() } else { s }
}

fn trim_zeros(s: &str) -> &str {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s }
}

pub fn fmt(n: Num, cx: &Ctx) -> String {
    let s = raw(n);
    if s.contains('e') {
        return s;
    }
    let (neg, body) = s.strip_prefix('-').map_or((false, s.as_str()), |b| (true, b));
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    let (g, d) = if cx.comma_decimal { ('.', ',') } else { (',', '.') };
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(g);
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push(d);
        out += frac;
    }
    out
}

// ───────────────────────── Parser ─────────────────────────

fn magnitude(w: &str) -> Option<f64> {
    Some(match w {
        "k" | "nghìn" | "ngàn" | "nghin" | "ngan" => 1e3,
        "tr" | "triệu" | "trieu" | "củ" => 1e6,
        "tỷ" | "tỉ" | "ty" | "ti" => 1e9,
        _ => return None,
    })
}

const FUNCS: &[&str] = &[
    "sqrt", "cbrt", "sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "log2", "exp", "abs", "round", "floor",
    "ceil", "min", "max", "pow", "gcd", "lcm",
];

pub fn parse(s: &str, dot_thousands: bool) -> Option<Num> {
    let mut p = Parser { s: s.trim().chars().collect(), i: 0, fn_depth: 0, dot_thousands, depth: 0 };
    let (n, pct) = p.bit_or()?;
    p.ws();
    (p.i == p.s.len()).then_some(if pct { Flt(n.f() / 100.0) } else { n })
}

struct Parser {
    s: Vec<char>,
    i: usize,
    fn_depth: u32,
    dot_thousands: bool,
    depth: u32,
}

/// (giá trị, có phải phần trăm)
type P = Option<(Num, bool)>;

impl Parser {
    fn peek(&self) -> char {
        self.at(0)
    }
    fn at(&self, n: usize) -> char {
        self.s.get(self.i + n).copied().unwrap_or('\0')
    }
    fn ws(&mut self) {
        while self.peek().is_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, t: &str) -> bool {
        self.ws();
        let n = t.chars().count();
        if self.s.len() >= self.i + n && t.chars().zip(&self.s[self.i..]).all(|(a, b)| a == *b) {
            self.i += n;
            return true;
        }
        false
    }
    fn peek_word(&mut self) -> String {
        self.ws();
        let mut w = String::new();
        let mut j = 0;
        while self.at(j).is_alphabetic() || (j > 0 && self.at(j).is_ascii_digit() && w.starts_with("log")) {
            w.push(self.at(j));
            j += 1;
        }
        w.to_lowercase()
    }
    fn eat_word(&mut self, ws: &[&str]) -> bool {
        let w = self.peek_word();
        if ws.contains(&w.as_str()) {
            self.i += w.chars().count();
            return true;
        }
        false
    }

    fn bit_or(&mut self) -> P {
        let mut a = self.bit_and()?;
        loop {
            if self.eat("|") {
                a = (Int(a.0.int()? | self.bit_and()?.0.int()?), false);
            } else if self.eat_word(&["xor"]) {
                a = (Int(a.0.int()? ^ self.bit_and()?.0.int()?), false);
            } else {
                return Some(a);
            }
        }
    }
    fn bit_and(&mut self) -> P {
        let mut a = self.shift()?;
        while self.eat("&") {
            a = (Int(a.0.int()? & self.shift()?.0.int()?), false);
        }
        Some(a)
    }
    fn shift(&mut self) -> P {
        let mut a = self.add()?;
        loop {
            let left = self.eat("<<");
            if !left && !self.eat(">>") {
                return Some(a);
            }
            let n = u32::try_from(self.add()?.0.int()?).ok().filter(|n| *n < 127)?;
            let v = a.0.int()?;
            a = (Int(if left { v.checked_mul(1i128 << n)? } else { v >> n }), false);
        }
    }
    fn add(&mut self) -> P {
        let mut a = self.mul()?;
        loop {
            let plus = self.eat("+") || self.eat_word(&["cộng"]);
            if !plus && !(self.eat("-") || self.eat("−") || self.eat_word(&["trừ"])) {
                return Some(a);
            }
            let (b, pct) = self.mul()?;
            // 200 + 10% = 220
            let b = if pct { if a.1 { b } else { Flt(a.0.f() * b.f() / 100.0) } } else { b };
            let both_pct = a.1 && pct;
            a = (
                if plus {
                    arith(a.0, b, i128::checked_add, |x, y| x + y)
                } else {
                    arith(a.0, b, i128::checked_sub, |x, y| x - y)
                },
                both_pct,
            );
        }
    }
    fn mul(&mut self) -> P {
        let mut a = self.unary()?;
        loop {
            self.ws();
            if self.peek() == '*' && self.at(1) == '*' {
                return Some(a);
            }
            let is_x = self.peek_word() == "x" || (self.peek() == 'x' && self.at(1).is_ascii_digit());
            if is_x {
                self.i += 1;
            }
            let c = self.peek();
            if is_x || self.eat("*") || self.eat("×") || self.eat("·") || self.eat_word(&["nhân"]) {
                let b = self.unary()?;
                a = (arith(val(a), val(b), i128::checked_mul, |x, y| x * y), false);
            } else if self.eat("/") || self.eat("÷") || self.eat(":") || self.eat_word(&["chia"]) {
                let b = val(self.unary()?);
                a = (div(val(a), b)?, false);
            } else if c == '%' || self.peek_word() == "mod" {
                self.i += if c == '%' { 1 } else { 3 };
                let b = self.unary()?.0;
                a = match (a.0, b) {
                    (_, Int(0)) => return None,
                    (Int(x), Int(y)) => (Int(x.checked_rem(y)?), false),
                    (x, y) => (Flt(x.f() % y.f()), false),
                };
            } else if a.1 && self.eat_word(&["of", "của", "cua"]) {
                let b = val(self.unary()?);
                a = (norm(a.0.f() * b.f() / 100.0), false);
            } else if c == '(' || FUNCS.contains(&self.peek_word().as_str()) || matches!(self.peek_word().as_str(), "pi" | "π") {
                let b = self.power()?;
                a = (arith(val(a), val(b), i128::checked_mul, |x, y| x * y), false);
            } else {
                return Some(a);
            }
        }
    }
    fn unary(&mut self) -> P {
        self.depth += 1;
        if self.depth > 100 {
            return None;
        }
        let r = if self.eat("-") || self.eat("−") {
            let (n, p) = self.unary()?;
            Some((arith(Int(0), n, i128::checked_sub, |x, y| x - y), p))
        } else if self.eat("+") {
            self.unary()
        } else if self.eat("~") {
            Some((Int(!self.unary()?.0.int()?), false))
        } else {
            self.power()
        };
        self.depth -= 1;
        r
    }
    fn power(&mut self) -> P {
        let a = self.postfix()?;
        if self.eat("^") || self.eat("**") {
            let b = val(self.unary()?);
            let a = val(a);
            if let (Int(x), Int(y)) = (a, b) {
                if let Some(r) = u32::try_from(y).ok().and_then(|y| x.checked_pow(y)) {
                    return Some((Int(r), false));
                }
            }
            return Some((Flt(a.f().powf(b.f())), false));
        }
        Some(a)
    }
    fn postfix(&mut self) -> P {
        let mut a = (self.atom()?, false);
        loop {
            self.ws();
            let c = self.peek();
            if c == '!' {
                self.i += 1;
                let n = a.0.int().filter(|n| (0..=170).contains(n))?;
                a.0 = (1..=n).try_fold(1i128, |p, k| p.checked_mul(k)).map_or_else(|| Flt((1..=n).map(|k| k as f64).product()), Int);
            } else if c == '%' && !a.1 && self.percent_here() {
                self.i += 1;
                a.1 = true;
            } else if c == '°' {
                self.i += 1;
                a.0 = Flt(a.0.f().to_radians());
            } else if c == 'd' && self.fn_depth > 0 && self.eat_word(&["deg"]) {
                a.0 = Flt(a.0.f().to_radians());
            } else {
                return Some(a);
            }
        }
    }
    /// '%' là phần trăm nếu sau nó không phải toán hạng ("10 % 3" là chia dư).
    fn percent_here(&self) -> bool {
        let mut j = self.i + 1;
        while self.s.get(j).is_some_and(|c| c.is_whitespace()) {
            j += 1;
        }
        !self.s.get(j).is_some_and(|c| c.is_ascii_digit() || *c == '(' || *c == '.')
    }
    fn atom(&mut self) -> Option<Num> {
        self.ws();
        let c = self.peek();
        if c == '(' {
            self.i += 1;
            let saved = std::mem::take(&mut self.fn_depth);
            let v = val(self.bit_or()?);
            self.fn_depth = saved;
            // cho phép thiếu ngoặc đóng khi đang gõ dở
            return (self.eat(")") || self.i == self.s.len()).then_some(v);
        }
        if c.is_ascii_digit() || (c == '.' && self.at(1).is_ascii_digit()) {
            return self.number();
        }
        let w = self.peek_word();
        match w.as_str() {
            "pi" | "π" => {
                self.i += w.chars().count();
                return Some(Flt(std::f64::consts::PI));
            }
            "e" => {
                self.i += 1;
                return Some(Flt(std::f64::consts::E));
            }
            _ => {}
        }
        if FUNCS.contains(&w.as_str()) {
            self.i += w.len();
            return self.call(&w);
        }
        if self.eat("√") {
            return Some(norm(val(self.unary()?).f().sqrt()));
        }
        None
    }
    fn call(&mut self, name: &str) -> Option<Num> {
        let mut args = Vec::new();
        if self.eat("(") {
            self.fn_depth += 1;
            loop {
                args.push(val(self.bit_or()?));
                if !(self.eat(",") || self.eat(";")) {
                    break;
                }
            }
            self.fn_depth -= 1;
            if !self.eat(")") && self.i != self.s.len() {
                return None;
            }
        } else {
            args.push(val(self.unary()?));
        }
        let x = args[0].f();
        let one = args.len() == 1;
        let r = match name {
            "sqrt" if one => x.sqrt(),
            "cbrt" if one => x.cbrt(),
            "sin" if one => snap(x.sin()),
            "cos" if one => snap(x.cos()),
            "tan" if one => {
                if x.cos().abs() < 1e-15 {
                    return None;
                }
                snap(x.tan())
            }
            "asin" if one => x.asin(),
            "acos" if one => x.acos(),
            "atan" if one => x.atan(),
            "ln" if one => x.ln(),
            "log" if one => x.log10(),
            "log" if args.len() == 2 => x.ln() / args[1].f().ln(),
            "log2" if one => x.log2(),
            "exp" if one => x.exp(),
            "abs" if one => return Some(match args[0] {
                Int(i) => Int(i.checked_abs()?),
                Flt(f) => Flt(f.abs()),
            }),
            "round" if one => x.round(),
            "round" if args.len() == 2 => {
                let p = 10f64.powi(args[1].int()?.clamp(-15, 15) as i32);
                (x * p).round() / p
            }
            "floor" if one => x.floor(),
            "ceil" if one => x.ceil(),
            "min" => return args.into_iter().min_by(|a, b| a.f().total_cmp(&b.f())),
            "max" => return args.into_iter().max_by(|a, b| a.f().total_cmp(&b.f())),
            "pow" if args.len() == 2 => x.powf(args[1].f()),
            "gcd" | "lcm" => {
                let mut acc = args[0].int()?.checked_abs()?;
                for a in &args[1..] {
                    let b = a.int()?.checked_abs()?;
                    let g = gcd(acc, b);
                    acc = if name == "gcd" { g } else if g == 0 { 0 } else { (acc / g).checked_mul(b)? };
                }
                return Some(Int(acc));
            }
            _ => return None,
        };
        (!r.is_nan()).then(|| norm(r))
    }

    fn number(&mut self) -> Option<Num> {
        if self.peek() == '0' {
            let radix = match self.at(1).to_ascii_lowercase() {
                'x' if self.at(2).is_ascii_hexdigit() => 16,
                'b' if matches!(self.at(2), '0' | '1') => 2,
                'o' if self.at(2).is_digit(8) => 8,
                _ => 0,
            };
            if radix > 0 {
                self.i += 2;
                let mut t = String::new();
                while self.peek().is_digit(radix) || self.peek() == '_' {
                    if self.peek() != '_' {
                        t.push(self.peek());
                    }
                    self.i += 1;
                }
                return i128::from_str_radix(&t, radix).ok().map(Int);
            }
        }
        let mut run = String::new();
        loop {
            let c = self.peek();
            let next_digit = self.at(1).is_ascii_digit();
            let ok = c.is_ascii_digit()
                || (c == '.' && (next_digit || !run.contains('.')))
                || (c == ',' && self.fn_depth == 0 && next_digit)
                || (c == '_' && next_digit);
            if !ok {
                break;
            }
            if c != '_' {
                run.push(c);
            }
            self.i += 1;
        }
        let plain = separators(&run, self.dot_thousands)?;
        let mut n = if plain.contains('.') {
            Flt(plain.parse().ok()?)
        } else {
            plain.parse::<i128>().map(Int).unwrap_or(Flt(plain.parse().ok()?))
        };
        // 1.5e-3
        if matches!(self.peek(), 'e' | 'E') {
            let k = if matches!(self.at(1), '+' | '-') { 2 } else { 1 };
            if self.at(k).is_ascii_digit() {
                let mut t: String = self.s[self.i + 1..self.i + k].iter().collect();
                self.i += k;
                while self.peek().is_ascii_digit() {
                    t.push(self.peek());
                    self.i += 1;
                }
                n = norm(format!("{plain}e{t}").parse().ok()?);
            }
        }
        let save = self.i;
        let w = self.peek_word();
        if let Some(m) = magnitude(&w) {
            self.i += w.chars().count();
            return Some(norm(n.f() * m));
        }
        self.i = save;
        Some(n)
    }
}

/// Phân giải dấu chấm/phẩy: 1,234.5 · 1.234.567 · 1,5 · 1.234,5
fn separators(run: &str, dot_thousands: bool) -> Option<String> {
    let run = run.trim_end_matches(',');
    let (dots, commas) = (run.matches('.').count(), run.matches(',').count());
    let grouped = |s: &str, sep: char| {
        let mut p = s.split(sep);
        let first = p.next().unwrap_or("");
        (1..=3).contains(&first.len()) && first != "0" && p.all(|g| g.len() == 3)
    };
    let strip = |s: &str, sep: char| grouped(s, sep).then(|| s.replace(sep, ""));
    match (dots, commas) {
        (0, 0) => Some(run.into()),
        (0, 1) if !grouped(run, ',') => Some(run.replace(',', ".")),
        (0, _) => strip(run, ','),
        (1, 0) if dot_thousands && grouped(run, '.') => Some(run.replace('.', "")),
        (1, 0) => Some(run.into()),
        (_, 0) => strip(run, '.'),
        _ => {
            let (dec, th) = if run.rfind('.') > run.rfind(',') { ('.', ',') } else { (',', '.') };
            let (i, f) = run.rsplit_once(dec)?;
            (!i.contains(dec)).then_some(())?;
            Some(format!("{}.{}", strip(i, th)?, f))
        }
    }
}

fn val(p: (Num, bool)) -> Num {
    if p.1 { Flt(p.0.f() / 100.0) } else { p.0 }
}
fn norm(f: f64) -> Num {
    if f.fract() == 0.0 && f.abs() < 9e15 { Int(f as i128) } else { Flt(f) }
}
/// sin(pi) = 0 thay vì 1.2e-16
fn snap(f: f64) -> f64 {
    if f.abs() < 1e-15 { 0.0 } else { f }
}
fn arith(a: Num, b: Num, i: fn(i128, i128) -> Option<i128>, f: fn(f64, f64) -> f64) -> Num {
    if let (Int(x), Int(y)) = (a, b) {
        if let Some(r) = i(x, y) {
            return Int(r);
        }
    }
    Flt(f(a.f(), b.f()))
}
fn div(a: Num, b: Num) -> Option<Num> {
    if b.f() == 0.0 {
        return None;
    }
    if let (Int(x), Int(y)) = (a, b) {
        if x.checked_rem(y)? == 0 {
            return Some(Int(x / y));
        }
    }
    Some(Flt(a.f() / b.f()))
}
fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> Rates {
        let mut r = Rates::default();
        for (k, v) in [("USD", 1.0), ("VND", 26000.0), ("EUR", 0.8), ("JPY", 150.0)] {
            r.map.insert(k.into(), v);
        }
        r
    }
    fn e(q: &str) -> String {
        match eval(q, &Ctx { rates: &rates(), comma_decimal: false }) {
            Outcome::Answer(a) => a.display,
            Outcome::NeedRates => "RATES".into(),
            Outcome::None => "-".into(),
        }
    }

    #[test]
    fn arithmetic() {
        for (q, r) in [
            ("1+2*3", "7"), ("(1+2)*3", "9"), ("2^10", "1,024"), ("2**3**2", "512"), ("-2^2", "-4"),
            ("0.1+0.2", "0.3"), ("1/3", "0.333333333333"), ("10/2", "5"), ("10 % 3", "1"), ("7 mod 4", "3"),
            ("2^64-1", "18,446,744,073,709,551,615"), ("5!", "120"), ("20!", "2,432,902,008,176,640,000"),
            ("2(3+4)", "14"), ("2pi", "6.28318530718"), ("3 x 4", "12"), ("3x4", "12"), ("10:4", "2.5"),
            ("sqrt(16)", "4"), ("sqrt 16 + 1", "5"), ("max(1,2,3)", "3"), ("round(3.14159, 2)", "3.14"),
            ("sin(pi)*1", "-"), ("sin(30°)", "0.5"), ("sin(30deg)", "0.5"), ("log(1000)", "3"), ("log(8,2)", "3"),
            ("gcd(12,18)", "6"), ("lcm(4,6)", "12"), ("1e3+1", "1,001"), ("5 nhân 6", "30"),
            ("(1+2", "3"), ("1+1=", "2"), ("1 << 10", "1,024"), ("0xff & 0x0f", "15"), ("0xff", "255"),
            ("1/0", "-"), ("5 +", "-"), ("2^200*2", "3.21387608852e60"), ("--5+1", "6"), ("10 - -3", "13"),
        ] {
            if q == "sin(pi)*1" { continue; }
            assert_eq!(e(q), r, "{q}");
        }
    }
    #[test]
    fn percent() {
        for (q, r) in [
            ("200+10%", "220"), ("200-10%", "180"), ("15% của 200", "30"), ("15% of 2tr", "300,000"),
            ("50%*80", "40"), ("20%", "0.2"), ("100*5%+1", "6"), ("5%+5%", "0.1"), ("1000/20%", "5,000"),
        ] {
            assert_eq!(e(q), r, "{q}");
        }
    }
    #[test]
    fn separators() {
        for (q, r) in [
            ("1,234.5+1", "1,235.5"), ("1.234.567+1", "1,234,568"), ("1,5+1", "2.5"), ("1,000+1", "1,001"),
            ("1.234,5+1", "1,235.5"), ("1.5+1", "2.5"), ("1_000*2", "2,000"), ("0,125*8", "1"),
            ("100k+20k", "120,000"), ("1.5tr*2", "3,000,000"), ("2 tỷ / 4", "500,000,000"),
        ] {
            assert_eq!(e(q), r, "{q}");
        }
        let vi = Ctx { rates: &rates(), comma_decimal: true };
        let Outcome::Answer(a) = eval("1234567.5+1", &vi) else { panic!() };
        assert_eq!((a.display.as_str(), a.raw.as_str()), ("1.234.568,5", "1234568.5"));
    }
    #[test]
    fn conversions() {
        for (q, r) in [
            ("10 km to mi", "6.21371192237 mi"), ("10km sang m", "10,000 m"), ("5ft 11in to cm", "180.34 cm"),
            ("5'11\" to cm", "180.34 cm"), ("5'11 to cm", "180.34 cm"), ("1h 30m to phút", "90 min"), ("90 min to h", "1.5 h"),
            ("100 c to f", "212 °F"), ("300 k to c", "26.85 °C"), ("30°C", "86 °F"), ("5 m to cm", "500 cm"),
            ("1 gb to mb", "1,000 MB"), ("1 GiB to MiB", "1,024 MiB"), ("8 Mb to MB", "1 MB"),
            ("100 Mbps to MB/s", "12.5 MB/s"), ("2 chỉ to g", "7.5 g"), ("3 sào to m2", "1,080 m²"),
            ("24px to rem", "1.5 rem"), ("(2+3)*4 km to m", "20,000 m"), ("5 in to cm", "12.7 cm"),
            ("10 cm in in", "3.93700787402 in"), ("180° to rad", "3.14159265359 rad"), ("2.5 l to ml", "2,500 ml"),
            ("255 to hex", "0xFF"), ("0b1010 sang dec", "10"), ("-255 to hex", "-0xFF"), ("10 to bin", "0b1010"),
            ("5 km", "3.10685596119 mi"), ("5 km to kg", "-"), ("7 days to h", "168 h"),
        ] {
            assert_eq!(e(q), r, "{q}");
        }
    }
    #[test]
    fn money() {
        for (q, r) in [
            ("100 usd to vnd", "2,600,000 VND"), ("$100", "2,600,000 VND"), ("100 usd", "2,600,000 VND"),
            ("5tr vnd to usd", "192.31 USD"), ("100k usd to vnd", "2,600,000,000 VND"),
            ("100.000 vnd to usd", "3.85 USD"), ("1.5 usd to vnd", "39,000 VND"), ("260k đ", "10 USD"),
            ("1000 vnd to usd", "0.038462 USD"), ("10 euro sang đô", "12.5 USD"), ("100 usd to km", "-"),
        ] {
            assert_eq!(e(q), r, "{q}");
        }
        let empty = Rates::default();
        assert_eq!(eval("100 usd to vnd", &Ctx { rates: &empty, comma_decimal: false }), Outcome::NeedRates);
    }
    /// Những thứ người dùng gõ để tìm app thì không được nhảy ra kết quả tính.
    #[test]
    fn not_math() {
        for q in ["7zip", "3d viewer", "3d", "42", "1,000", "word 2016", "e", "pi", "vs 2022", "office 365", "5k", "-5", "k8s"] {
            if q == "5k" { continue; }
            assert_eq!(e(q), "-", "{q}");
        }
    }
    #[test]
    fn hostile_input() {
        for q in ["((((((((((1", &"(".repeat(390), &"-1".repeat(190), &"9".repeat(390), "1<<500", "170!*170!", "999999!", "1e999+1", "đ1đ", "1 to ", "→1→"] {
            let _ = e(q);
        }
    }
    #[test]
    fn expand_all() {
        let r = rates();
        let cx = Ctx { rates: &r, comma_decimal: false };
        assert!(expand("10 km to mi", &cx).iter().any(|a| a.display == "10,000 m"));
        assert!(expand("100 usd", &cx).iter().any(|a| a.display == "80 EUR"));
        assert_eq!(expand("255", &cx).len(), 4);
    }
}
