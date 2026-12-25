//! Quản lý cửa sổ: lệnh trong ô tìm kiếm, phím tắt, cỡ tự đặt. Tính toán ở `vut_core::layout`, dời thật ở `win/winman.rs`.
use super::*;
use crate::win::winman::{Act, Fail};
use vut_core::layout::{self, Cmd, Custom, Cycle, Opts, GAP_MAX};

pub struct Arrange(pub Sh);

/// Tiền tố của cỡ tự đặt trong config.ini, theo sau là số thứ tự.
const CUSTOM: &str = "win_custom_";

pub fn opts(sh: &Sh) -> Opts {
    let c = sh.config.borrow();
    Opts { cycle: Cycle::from_key(c.get("win_cycle", "none")), gap: c.int("win_gap", 0).clamp(0, GAP_MAX as i64) as i32 }
}

// ── cỡ tự đặt ──
pub fn customs(sh: &Sh) -> Vec<Custom> {
    let c = sh.config.borrow();
    let mut v: Vec<Custom> = c.prefix(CUSTOM).filter_map(|(k, v)| Custom::parse(k.parse().ok()?, v)).collect();
    v.sort_by_key(|c| c.id);
    v
}
pub fn custom(sh: &Sh, id: u32) -> Option<Custom> {
    customs(sh).into_iter().find(|c| c.id == id)
}
pub fn save_custom(sh: &Sh, c: &Custom) {
    sh.config.borrow_mut().set(&format!("{CUSTOM}{}", c.id), &c.line());
}
pub fn new_custom(sh: &Sh) -> Custom {
    let id = customs(sh).last().map_or(1, |c| c.id + 1);
    let c = Custom::new(id, tf("Custom size {}", &[&id]));
    save_custom(sh, &c);
    c
}
/// Xoá cả phím tắt và alias, để cỡ tạo sau không vô tình dùng lại.
pub fn remove_custom(sh: &Sh, id: u32) {
    let mut c = sh.config.borrow_mut();
    c.remove(&format!("{CUSTOM}{id}"));
    c.remove(&hotkey(&custom_id(id)));
    let _ = sh.aliases.borrow_mut().set(&format!("cmd:win-{}", custom_id(id)), "", "");
}
pub fn custom_id(id: u32) -> String {
    format!("custom-{id}")
}
pub fn custom_sub(c: &Custom) -> String {
    format!("{} × {}", c.w, c.h)
}

/// Lệnh theo mã: mã trong `layout::GROUPS`, hoặc `custom-…`.
pub fn act_of(sh: &Sh, id: &str) -> Option<Act> {
    match id.strip_prefix("custom-") {
        Some(n) => custom(sh, n.parse().ok()?).map(Act::Custom),
        None => layout::defs().find(|d| d.id == id).map(|d| Act::Cmd(d.cmd)),
    }
}

// ── phím tắt ──
pub fn hotkey(id: &str) -> String {
    format!("hotkey_win_{id}")
}
/// Mã của mọi lệnh gán phím được.
pub fn ids(sh: &Sh) -> Vec<String> {
    layout::defs().map(|d| d.id.to_string()).chain(customs(sh).iter().map(|c| custom_id(c.id))).collect()
}
/// Phím đang gán, None = chưa có hoặc đã tắt.
pub fn combo(sh: &Sh, id: &str) -> Option<String> {
    Some(sh.config.borrow().get(&hotkey(id), "off").to_string()).filter(|k| k != "off")
}
/// Khoá cấu hình của lệnh Vụt khác đang dùng tổ hợp này.
pub fn taken(sh: &Sh, key: &str, combo_: &str) -> bool {
    settings::HOTKEYS.iter().any(|(k, _, d)| *k != key && sh.config.borrow().get(k, d) == combo_)
        || ids(sh).iter().any(|id| hotkey(id) != key && combo(sh, id).as_deref() == Some(combo_))
}
pub struct Preset {
    /// (khoá cấu hình, phím)
    pub set: Vec<(String, &'static str)>,
    /// Số phím người dùng tự đặt sẽ bị thay.
    pub replaces: usize,
}
/// Bộ phím kiểu Rectangle. Lệnh ngoài bộ giữ phím cũ; phím mà lệnh ngoài bộ đang dùng thì bỏ qua.
pub fn preset(sh: &Sh) -> Preset {
    let covered = |id: &str| layout::defs().any(|d| d.id == id && !d.key.is_empty());
    let mut used: Vec<String> = settings::HOTKEYS.iter().map(|(k, _, d)| sh.config.borrow().get(k, d).to_string()).collect();
    used.extend(ids(sh).iter().filter(|id| !covered(id)).filter_map(|id| combo(sh, id)));
    let set: Vec<_> = layout::defs().filter(|d| !d.key.is_empty() && !used.iter().any(|u| u == d.key)).collect();
    let replaces = set.iter().filter(|d| combo(sh, d.id).is_some_and(|k| k != d.key)).count();
    Preset { set: set.into_iter().map(|d| (hotkey(d.id), d.key)).collect(), replaces }
}

pub fn why(f: Fail) -> &'static str {
    match f {
        Fail::None => tr("No window to arrange"),
        Fail::Fullscreen => tr("Leave full screen first, then try again"),
        Fail::Busy => tr("That app isn't responding"),
        Fail::Denied => tr("That app runs as administrator, so Vụt can't move it"),
    }
}

/// Hình thu nhỏ của lệnh: phần màn hình được tô.
fn icon(c: Cmd) -> Icon {
    let r = match c {
        Cmd::AlmostMaximize | Cmd::Larger => [0.1, 0.12, 0.9, 0.88],
        Cmd::Reasonable => [0.2, 0.2, 0.8, 0.8],
        Cmd::Center | Cmd::Smaller => [0.28, 0.28, 0.72, 0.72],
        Cmd::MaxHeight => [0.3, 0.0, 0.7, 1.0],
        Cmd::MaxWidth => [0.0, 0.3, 1.0, 0.7],
        Cmd::MoveLeft => [0.1, 0.25, 0.5, 0.75],
        Cmd::MoveRight => [0.5, 0.25, 0.9, 0.75],
        Cmd::MoveUp => [0.3, 0.1, 0.7, 0.55],
        Cmd::MoveDown => [0.3, 0.45, 0.7, 0.9],
        Cmd::EdgeLeft => [0.0, 0.25, 0.4, 0.75],
        Cmd::EdgeRight => [0.6, 0.25, 1.0, 0.75],
        Cmd::EdgeTop => [0.3, 0.0, 0.7, 0.5],
        Cmd::EdgeBottom => [0.3, 0.5, 0.7, 1.0],
        Cmd::Restore => return Icon::Glyph(Glyph::Restart, Hue::La),
        Cmd::NextDisplay | Cmd::PrevDisplay | Cmd::NextDesktop | Cmd::PrevDesktop => return Icon::Glyph(Glyph::Swap, Hue::La),
        Cmd::Fullscreen => [0.0, 0.0, 1.0, 1.0],
        _ => c.cells().unwrap_or_default(),
    };
    Icon::Area(r.map(|v| v as f32), Hue::La)
}
fn custom_icon(c: &Custom) -> Icon {
    let d = layout::Display { area: layout::Rect::new(0, 0, 1920, 1080), scale: 1.0 };
    let r = c.rect(&d, 0);
    Icon::Area([r.l as f32 / 1920.0, r.t as f32 / 1080.0, r.r as f32 / 1920.0, r.b as f32 / 1080.0], Hue::La)
}

impl Extension for Arrange {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let sh = &self.0;
        let mut v = vec![];
        if let Some(s) = q.both("Window management").or_else(|| q.score("window manager snap layout cua so")).filter(|_| !q.empty()) {
            v.push(Item::new("cmd:windows", Icon::Glyph(Glyph::Window, Hue::Da), tr("Window management"), || vec![act(tr("Open"), |c| { c.op(Op::Windows); })])
                .sub(tr("Shortcuts, gaps and custom sizes")).tag("Vụt").section(tr("Commands")).score(s));
        }
        if !sh.config.borrow().flag("win_root", true) {
            return v;
        }
        let mut add = |id: &str, icon: Icon, title: &str, sub: String, score: i32| {
            let key = format!("cmd:win-{id}");
            // Chưa gõ gì thì chỉ góp lệnh đã ghim, không lấn chỗ ứng dụng
            if q.empty() && !sh.usage.borrow().get(&key).2 {
                return;
            }
            let run = id.to_string();
            let tag = combo(sh, id).unwrap_or_else(|| tr("Window").into());
            v.push(Item::new(key, icon, title, move || {
                let id = run.clone();
                vec![act(tr("Run"), move |c| { c.op(Op::Window(id.clone())); }), act(tr("Window settings"), |c| { c.op(Op::Windows); })]
            }).sub(sub).tag(tag).section(tr("Commands")).score(score));
        };
        for d in layout::defs() {
            // Trừ điểm một chút: cùng độ khớp thì ứng dụng và file đứng trước
            if let Some(s) = q.both(d.name).or_else(|| q.score(d.words).map(|s| s - 50)) {
                add(d.id, icon(d.cmd), tr(d.name), String::new(), s - 20);
            }
        }
        for c in customs(sh) {
            if let Some(s) = q.score(&c.name).or_else(|| q.score("window custom size").map(|s| s - 50)) {
                add(&custom_id(c.id), custom_icon(&c), &c.name, custom_sub(&c), s - 20);
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::shared, *};

    fn keys(sh: &Sh, q: &str) -> Vec<String> {
        Arrange(sh.clone()).root(&Query::new(q)).into_iter().map(|i| i.key).collect()
    }
    #[test]
    fn found_in_both_languages_and_hidden_when_idle() {
        let sh = shared("arrange");
        for (q, k) in [("left half", "left-half"), ("nua trai", "left-half"), ("khoi phuc", "restore"), ("snap right", "right-half"), ("1/3", "first-third")] {
            assert!(keys(&sh, q).contains(&format!("cmd:win-{k}")), "{q}");
        }
        assert!(keys(&sh, "").is_empty());
        sh.usage.borrow_mut().toggle_pin("cmd:win-left-half");
        assert_eq!(keys(&sh, ""), ["cmd:win-left-half"]);
        sh.config.borrow_mut().set("win_root", "0");
        assert!(keys(&sh, "left half").is_empty());
        assert_eq!(keys(&sh, "window management"), ["cmd:windows"]);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn every_command_can_be_run_and_aliased() {
        let sh = shared("arrange-find");
        let c = new_custom(&sh);
        let mut ext = Arrange(sh.clone());
        for id in ids(&sh) {
            assert!(act_of(&sh, &id).is_some(), "{id}");
            let i = ext.find(&format!("cmd:win-{id}")).unwrap_or_else(|| panic!("{id}"));
            assert!(i.aliasable(), "{id}");
        }
        assert_eq!(act_of(&sh, "custom-1"), Some(Act::Custom(c)));
        assert_eq!(act_of(&sh, "custom-9"), None);
        assert_eq!(act_of(&sh, "nope"), None);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn custom_sizes_are_saved_and_removed_with_their_shortcut() {
        let sh = shared("arrange-custom");
        let mut a = new_custom(&sh);
        a.name = "Đọc = sách".into();
        save_custom(&sh, &a);
        assert_eq!(new_custom(&sh).id, 2);
        sh.config.borrow_mut().set(&hotkey("custom-1"), "Ctrl+Alt+1");
        sh.aliases.borrow_mut().set("cmd:win-custom-1", "Đọc", "ds").unwrap();
        // Đọc lại từ đĩa
        *sh.config.borrow_mut() = Config::load(sh.data.join("config.ini"));
        assert_eq!(custom(&sh, 1), Some(a));
        remove_custom(&sh, 1);
        *sh.config.borrow_mut() = Config::load(sh.data.join("config.ini"));
        assert_eq!(customs(&sh).iter().map(|c| c.id).collect::<Vec<_>>(), [2]);
        assert_eq!(combo(&sh, "custom-1"), None);
        assert_eq!(sh.aliases.borrow().get("cmd:win-custom-1"), None);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn preset_keys_are_valid_and_respect_what_is_in_use() {
        let sh = shared("arrange-preset");
        for d in layout::defs().filter(|d| !d.key.is_empty()) {
            let (_, vk) = crate::win::sys::parse_hotkey(d.key).unwrap_or_else(|| panic!("{}", d.key));
            assert_eq!(d.key.rsplit('+').next().map(String::from), crate::win::sys::key_name(vk), "{}", d.key);
        }
        let all = preset(&sh);
        assert_eq!(all.replaces, 0);
        assert!(all.set.iter().any(|s| s.0 == "hotkey_win_left-half"));
        let set = |id: &str, k: &str| sh.config.borrow_mut().set(&hotkey(id), k);
        set("left-half", "Ctrl+Alt+1"); // sẽ bị thay
        set("right-half", "Ctrl+Alt+Right"); // đã đúng
        set("move-left", "Ctrl+Alt+U"); // lệnh ngoài bộ đang giữ phím của Góc trên trái
        let p = preset(&sh);
        assert_eq!(p.replaces, 1);
        assert_eq!(p.set.len(), all.set.len() - 1);
        assert!(!p.set.iter().any(|s| s.1 == "Ctrl+Alt+U"));
        assert!(taken(&sh, "hotkey", "Ctrl+Alt+U"));
        assert!(!taken(&sh, &hotkey("move-left"), "Ctrl+Alt+U"));
        assert!(taken(&sh, &hotkey("move-left"), "Ctrl+Alt+V"));
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn options_are_clamped() {
        let sh = shared("arrange-opts");
        assert_eq!(opts(&sh), Opts::default());
        sh.config.borrow_mut().set("win_gap", "9999");
        sh.config.borrow_mut().set("win_cycle", "sizes");
        assert_eq!(opts(&sh), Opts { cycle: Cycle::Sizes, gap: 64 });
        let _ = std::fs::remove_dir_all(&sh.data);
    }
}
