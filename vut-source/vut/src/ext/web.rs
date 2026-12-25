//! Mở URL và tìm trên web khi không có gì khớp hơn.
use super::*;
use crate::win::shell;

pub struct Web(pub Sh);

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
pub fn as_url(s: &str) -> Option<String> {
    let s = s.trim();
    if s.contains(char::is_whitespace) || s.len() > 2000 {
        return None;
    }
    if s.starts_with("https://") || s.starts_with("http://") {
        return Some(s.into());
    }
    let host = s.split(['/', '?', '#']).next()?;
    let tld = host.rsplit('.').next()?;
    let ok = host.contains('.')
        && ["com", "vn", "net", "org", "io", "dev", "app", "ai", "me", "co", "gg", "info"].contains(&tld)
        && host.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    ok.then(|| format!("https://{s}"))
}

pub fn search_url(sh: &Sh, q: &str) -> String {
    sh.config.borrow().get("search_url", "https://www.google.com/search?q=%s").replace("%s", &encode(q))
}

impl Extension for Web {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        if q.empty() {
            return vec![];
        }
        let raw = q.raw.trim().to_string();
        let go = |u: String| move || {
            let u = u.clone();
            let u2 = u.clone();
            vec![act(tr("Open in browser"), move |c| { shell::open(&u); c.hide(); }), act(tr("Copy URL"), move |c| { c.copy(u2.clone()).toast(tr("Copied")); })]
        };
        let mut out = vec![];
        if let Some(u) = as_url(&raw) {
            out.push(Item::new("web:url", Icon::Glyph(Glyph::Link, Hue::Bien), tf("Open {}", &[&raw]), go(u)).section(tr("Results")).score(2000));
        }
        let url = search_url(&self.0, &raw);
        out.push(Item::new("web:search", Icon::Glyph(Glyph::Web, Hue::Bien), tf("Search the web for “{}”", &[&raw]), go(url)).section(tr("Use this search to")).score(-100));
        out
    }
}
