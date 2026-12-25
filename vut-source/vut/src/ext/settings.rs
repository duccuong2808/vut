//! Lệnh mở cửa sổ Cài đặt, và đổi giao diện nhanh ngay từ ô tìm kiếm.
use super::*;
use crate::ui::theme::THEMES;

pub struct Settings(pub Sh);

pub const HOTKEYS: [(&str, &str, &str); 3] = [
    ("hotkey", mark("Open Vụt with"), "Alt+Space"),
    ("hotkey_clip", mark("Open clipboard with"), "Ctrl+Alt+V"),
    ("hotkey_note", mark("Open notes with"), "Ctrl+Alt+N"),
];

/// Phím tắt thuộc một tiện ích đang tắt thì không đăng ký.
pub fn hotkey_on(sh: &Shared, key: &str) -> bool {
    match key { "hotkey_clip" => sh.on(CLIP), "hotkey_note" => sh.on(NOTES), _ => true }
}

impl Extension for Settings {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let mut v = vec![];
        if let Some(s) = q.both("Settings").or_else(|| q.score("preferences options")) {
            v.push(Item::new("cmd:settings", Icon::Glyph(Glyph::Gear, Hue::Da), tr("Settings"), || vec![act(tr("Open"), |c| { c.op(Op::Settings); })])
                .tag("Vụt").section(tr("Commands")).score(s));
        }
        if let Some(s) = q.both("User guide").or_else(|| q.score("help guide tutorial huong dan cach dung")) {
            v.push(Item::new("cmd:guide", Icon::Glyph(Glyph::Info, Hue::Da), tr("User guide"), || vec![act(tr("Open"), |c| { c.op(Op::Guide); })])
                .sub(tr("Shortcuts and examples for everything Vụt can do")).tag("Vụt").section(tr("Commands")).score(s));
        }
        if q.empty() {
            return v;
        }
        if let Some(s) = q.both("Extensions").or_else(|| q.score("addons plugins tien ich mo rong")) {
            v.push(Item::new("cmd:extensions", Icon::Glyph(Glyph::All, Hue::Da), tr("Extensions"), || vec![act(tr("Open"), |c| { c.op(Op::Extensions); })])
                .sub(tr("Turn features on or off")).tag("Vụt").section(tr("Commands")).score(s));
        }
        if let Some(s) = q.both("Aliases").or_else(|| q.score("alias shortcut name ten tat go tat")) {
            v.push(Item::new("cmd:aliases", Icon::Glyph(Glyph::Text, Hue::Da), tr("Aliases"), || vec![act(tr("Open"), |c| { c.op(Op::Aliases); })])
                .sub(tr("See, change and remove your aliases")).tag("Vụt").section(tr("Commands")).score(s));
        }
        // "theme", "giao diện", hoặc gõ thẳng tên bộ màu
        let asked = q.both("Appearance").or_else(|| q.score("theme")).is_some();
        let cur = self.0.config.borrow().get("theme", "auto").to_string();
        for (key, name) in THEMES {
            let s = q.both(name).or(asked.then_some(500));
            let Some(s) = s.filter(|_| q.any || q.folded.trim().chars().count() >= 3) else { continue };
            let sh = self.0.clone();
            v.push(Item::new(format!("cmd:theme-{key}"), Icon::Glyph(Glyph::Palette, Hue::Tim), tf("Appearance: {}", &[&tr(name)]), move || {
                let sh = sh.clone();
                vec![act(tr("Use this look"), move |c| { sh.config.borrow_mut().set("theme", key); c.op(Op::Reconfigure).refresh(); })]
            }).tag(if cur == key { tr("In use") } else { "" }).section(tr("Commands")).score(s - 50));
        }
        v
    }
}
