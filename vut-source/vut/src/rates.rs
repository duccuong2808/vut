//! Tỷ giá: parse JSON của open.er-api.com, cache ra file text.
use std::collections::BTreeMap;

pub const HOST: &str = "open.er-api.com";
pub const PATH: &str = "/v6/latest/USD";
pub const CREDIT: &str = "Rates By Exchange Rate API";
/// API cập nhật mỗi ngày một lần.
pub const MAX_AGE: i64 = 24 * 3600;

#[derive(Default, Clone)]
pub struct Rates {
    /// Mã tiền → số đơn vị đổi được từ 1 USD.
    pub map: BTreeMap<String, f64>,
    pub updated: i64,
    pub fetched: i64,
}

const KNOWN: &[&str] = &[
    "USD", "VND", "EUR", "JPY", "GBP", "CNY", "KRW", "THB", "SGD", "AUD", "CAD", "HKD", "TWD", "MYR", "IDR",
    "PHP", "INR", "CHF", "NZD", "SEK", "NOK", "DKK", "RUB", "LAK", "KHR", "AED", "BRL", "MXN", "PLN", "TRY",
];

/// Nhận tên tiền tệ người Việt hay gõ.
pub fn currency(name: &str, rates: &Rates) -> Option<String> {
    let low = name.trim().to_lowercase();
    let code = match low.as_str() {
        "đ" | "₫" | "đồng" | "dong" | "vnđ" | "vnd" => "VND",
        "$" | "đô" | "đô la" | "do la" | "đô-la" | "dollar" | "dollars" => "USD",
        "€" | "euro" | "euros" => "EUR",
        "¥" | "yên" | "yen" => "JPY",
        "£" | "bảng" | "bảng anh" => "GBP",
        "tệ" | "nhân dân tệ" | "rmb" => "CNY",
        "₩" | "won" => "KRW",
        "bạt" | "baht" | "bath" => "THB",
        _ => {
            let up = low.to_uppercase();
            return (KNOWN.contains(&up.as_str()) || rates.map.contains_key(&up)).then_some(up);
        }
    };
    Some(code.into())
}

pub fn no_minor_unit(code: &str) -> bool {
    matches!(code, "VND" | "JPY" | "KRW" | "IDR" | "LAK" | "KHR")
}

impl Rates {
    pub fn stale(&self, now: i64) -> bool {
        self.map.is_empty() || now - self.fetched > MAX_AGE
    }

    pub fn convert(&self, v: f64, from: &str, to: &str) -> Option<f64> {
        Some(v / self.map.get(from)? * self.map.get(to)?)
    }

    /// Parser tối thiểu cho đúng một dạng JSON phẳng này; không cần kéo cả serde vào.
    pub fn from_json(s: &str, now: i64) -> Option<Rates> {
        let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        if !compact.contains("\"result\":\"success\"") {
            return None;
        }
        let num_after = |key: &str| -> Option<i64> {
            let i = compact.find(key)? + key.len();
            compact[i..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
        };
        let i = compact.find("\"rates\":{")? + 9;
        let body = &compact[i..i + compact[i..].find('}')?];
        let mut map = BTreeMap::new();
        for pair in body.split(',') {
            let (k, v) = pair.split_once(':')?;
            let v: f64 = v.parse().ok()?;
            let k = k.trim_matches('"');
            if k.len() == 3 && v.is_finite() && v > 0.0 {
                map.insert(k.to_string(), v);
            }
        }
        map.contains_key("USD").then_some(Rates { map, updated: num_after("\"time_last_update_unix\":").unwrap_or(now), fetched: now })
    }

    pub fn to_text(&self) -> String {
        let mut s = format!("{} {}\n", self.updated, self.fetched);
        for (k, v) in &self.map {
            s += &format!("{k} {v}\n");
        }
        s
    }

    pub fn from_text(s: &str) -> Option<Rates> {
        let mut lines = s.lines();
        let (a, b) = lines.next()?.split_once(' ')?;
        let mut r = Rates { updated: a.parse().ok()?, fetched: b.parse().ok()?, ..Default::default() };
        for l in lines {
            let (k, v) = l.split_once(' ')?;
            r.map.insert(k.into(), v.parse().ok()?);
        }
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_and_cache() {
        let j = r#"{ "result": "success", "time_last_update_unix": 1766448000, "base_code":"USD",
            "rates": {"USD":1,"VND":26000.5,"EUR":0.85,"JPY":155} }"#;
        let r = Rates::from_json(j, 5).unwrap();
        assert_eq!(r.updated, 1766448000);
        assert_eq!(r.map["VND"], 26000.5);
        let r2 = Rates::from_text(&r.to_text()).unwrap();
        assert_eq!(r2.map, r.map);
        assert!(Rates::from_json(r#"{"result":"error","error-type":"x"}"#, 0).is_none());
        assert!(Rates::from_json("<html>", 0).is_none());
    }
}
