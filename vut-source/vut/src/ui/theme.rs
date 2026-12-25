//! Màu. Mặc định nền "mực" ngả xanh lá đậm, nhấn bằng vàng nghệ; thêm vài bộ màu khác
//! và "Kính lỏng": nền trong suốt làm mờ phía sau, viền sáng như mặt kính.
#[derive(Clone, Copy)]
pub struct Rgba(pub u32, pub f32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue { Nghe, La, Bien, San, Tim, Da }

pub struct Theme {
    pub light: bool,
    /// Nền trong suốt, Windows làm mờ phần phía sau cửa sổ.
    pub glass: bool,
    pub bg: u32,
    pub bg_top: u32,
    /// Bề mặt nổi: thẻ xem trước, bảng thao tác.
    pub card: u32,
    pub line: Rgba,
    pub text: u32,
    pub dim: u32,
    pub faint: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub danger: u32,
    /// Nền bảng thao tác nổi.
    pub panel: u32,
    /// Viền cửa sổ do Windows 11 vẽ.
    pub border: u32,
}

pub const DARK: Theme = Theme {
    light: false, glass: false, bg: 0x0F1513, bg_top: 0x18221E, card: 0x1A2320, line: Rgba(0xFFFFFF, 0.08),
    text: 0xEEF3EF, dim: 0x9DABA4, faint: 0x74827B, accent: 0xF4B23E, on_accent: 0x241800, danger: 0xFF8A75, panel: 0x212C28, border: 0x33403B,
};
pub const LIGHT: Theme = Theme {
    light: true, glass: false, bg: 0xF5F7F4, bg_top: 0xFFFFFF, card: 0xFFFFFF, line: Rgba(0x12241C, 0.10),
    text: 0x14201B, dim: 0x55645C, faint: 0x74827A, accent: 0xE09A12, on_accent: 0x241800, danger: 0xC23A22, panel: 0xFFFFFF, border: 0xD3DAD5,
};
pub const OCEAN: Theme = Theme {
    light: false, glass: false, bg: 0x0C1320, bg_top: 0x152034, card: 0x17233A, line: Rgba(0xFFFFFF, 0.08),
    text: 0xE8EEF8, dim: 0x98A6BD, faint: 0x6F7E96, accent: 0x5CC8FF, on_accent: 0x00243A, danger: 0xFF8A80, panel: 0x1C2A44, border: 0x2A3A55,
};
pub const SAKURA: Theme = Theme {
    light: true, glass: false, bg: 0xFBF3F5, bg_top: 0xFFFFFF, card: 0xFFFFFF, line: Rgba(0x3A1020, 0.10),
    text: 0x2A1A20, dim: 0x6E5560, faint: 0x93808A, accent: 0xE0567F, on_accent: 0xFFFFFF, danger: 0xC62F3A, panel: 0xFFFFFF, border: 0xEBCFD8,
};
pub const COFFEE: Theme = Theme {
    light: false, glass: false, bg: 0x17110D, bg_top: 0x231A14, card: 0x271D16, line: Rgba(0xFFFFFF, 0.08),
    text: 0xF3E9E0, dim: 0xB3A193, faint: 0x857367, accent: 0xE2A46A, on_accent: 0x2A1606, danger: 0xFF8A75, panel: 0x2E231A, border: 0x3D2F24,
};
pub const GLASS_DARK: Theme = Theme {
    light: false, glass: true, bg: 0x0E1218, bg_top: 0x1A2029, card: 0xFFFFFF, line: Rgba(0xFFFFFF, 0.14),
    text: 0xF5F8FB, dim: 0xE3E8EE, faint: 0xD6DDE4, accent: 0x7CC4FF, on_accent: 0x00223D, danger: 0xFF8A80, panel: 0x1E242D, border: 0x2F3236,
};
pub const GLASS_LIGHT: Theme = Theme {
    light: true, glass: true, bg: 0xEEF2F7, bg_top: 0xFFFFFF, card: 0xFFFFFF, line: Rgba(0x0A1420, 0.10),
    text: 0x0E1318, dim: 0x1C232B, faint: 0x252C35, accent: 0x0A7CFF, on_accent: 0xFFFFFF, danger: 0xC7302A, panel: 0xF7F9FC, border: 0xCDD1D6,
};

/// (khoá trong config, tên hiển thị). Tên được dịch lúc hiển thị.
pub const THEMES: [(&str, &str); 7] = [
    ("auto", vut_core::i18n::mark("Match Windows")),
    ("dark", vut_core::i18n::mark("Ink")),
    ("light", vut_core::i18n::mark("Light")),
    ("glass", vut_core::i18n::mark("Liquid Glass")),
    ("ocean", vut_core::i18n::mark("Night Ocean")),
    ("sakura", vut_core::i18n::mark("Cherry Blossom")),
    ("coffee", vut_core::i18n::mark("Coffee")),
];

/// Bộ màu theo khoá; `win_light` là chế độ sáng/tối của Windows.
pub fn by_key(key: &str, win_light: bool) -> &'static Theme {
    match key {
        "dark" => &DARK,
        "light" => &LIGHT,
        "glass" => if win_light { &GLASS_LIGHT } else { &GLASS_DARK },
        "glass_dark" => &GLASS_DARK,
        "glass_light" => &GLASS_LIGHT,
        "ocean" => &OCEAN,
        "sakura" => &SAKURA,
        "coffee" => &COFFEE,
        _ => if win_light { &LIGHT } else { &DARK },
    }
}

impl Theme {
    pub fn hue(&self, h: Hue) -> u32 {
        match (h, self.light) {
            (Hue::Nghe, false) => 0xF4B23E, (Hue::Nghe, true) => 0x9A6400,
            (Hue::La, false) => 0x6FD69A,   (Hue::La, true) => 0x1B7A45,
            (Hue::Bien, false) => 0x6CC4E8, (Hue::Bien, true) => 0x0F6C94,
            (Hue::San, false) => 0xFF9C85,  (Hue::San, true) => 0xB5442A,
            (Hue::Tim, false) => 0xC3A9F5,  (Hue::Tim, true) => 0x6A48B8,
            (Hue::Da, false) => 0xA9B7B0,   (Hue::Da, true) => 0x52625A,
        }
    }
    /// Bản đặc của bộ màu, cho cửa sổ không làm trong suốt được (ghi chú).
    pub fn solid(&self) -> &'static Theme {
        match (self.glass, self.light) {
            (true, true) => &LIGHT,
            (true, false) => &DARK,
            _ => by_key_ptr(self),
        }
    }
    /// Màu nhấn đọc được trên nền (vàng nghệ trên nền sáng thì tối lại).
    pub fn accent_text(&self) -> u32 {
        if self.light && !self.glass && self.accent == LIGHT.accent { self.hue(Hue::Nghe) } else { self.accent }
    }
}

fn by_key_ptr(t: &Theme) -> &'static Theme {
    for c in [&DARK, &LIGHT, &OCEAN, &SAKURA, &COFFEE] {
        if std::ptr::eq(c, t) {
            return c;
        }
    }
    if t.light { &LIGHT } else { &DARK }
}

/// Cách làm mờ phía sau nền kính.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blur {
    /// Nền Acrylic hệ thống của Windows 11 (DWMWA_SYSTEMBACKDROP_TYPE).
    System,
    /// Acrylic qua accent policy: chỉ có tác dụng với popup không khung.
    Acrylic,
    /// Blur nhẹ kiểu taskbar Windows 10, cũng chỉ cho popup không khung. Trong nhất.
    Light,
}
impl Blur {
    /// `key`: config `glass_blur` = auto | acrylic | blur | system. `framed`: cửa sổ có thanh tiêu đề.
    pub fn pick(key: &str, framed: bool) -> Blur {
        match key {
            // Accent policy làm cửa sổ có thanh tiêu đề đục hẳn: chỉ nền hệ thống mới trong
            _ if framed => Blur::System,
            "acrylic" => Blur::Acrylic,
            "system" => Blur::System,
            _ => Blur::Light,
        }
    }
}
/// Độ đậm lớp màu phủ lên kính. `strength`: config `glass_strength` = clear | normal | frosted.
/// Acrylic và nền hệ thống đã tự phủ màu nên chỉ cần thêm rất ít; Light thì không, phải tự phủ
/// đủ để chữ còn đọc được.
pub fn tint_alpha(blur: Blur, strength: &str) -> f32 {
    let (clear, normal, frosted) = match blur {
        Blur::Light => (0.16, 0.42, 0.48),
        Blur::System => (0.04, 0.16, 0.30),
        Blur::Acrylic => (0.02, 0.10, 0.24),
    };
    match strength { "clear" => clear, "frosted" => frosted, _ => normal }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framed_window_always_uses_system_backdrop() {
        // Accent policy (Acrylic, Light) làm cửa sổ có thanh tiêu đề đục hẳn
        for k in ["auto", "acrylic", "blur", "system", "?"] {
            assert_eq!(Blur::pick(k, true), Blur::System, "{k}");
        }
    }

    #[test]
    fn popup_follows_choice_and_auto_is_clearest() {
        assert_eq!(Blur::pick("auto", false), Blur::Light);
        assert_eq!(Blur::pick("acrylic", false), Blur::Acrylic);
        assert_eq!(Blur::pick("blur", false), Blur::Light);
        assert_eq!(Blur::pick("system", false), Blur::System);
    }

    /// Độ sáng tương đối theo WCAG.
    fn lum(c: [f32; 3]) -> f32 {
        let f = |v: f32| { let v = v / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    }
    fn rgb(c: u32) -> [f32; 3] { [16, 8, 0].map(|s| (c >> s & 255) as f32) }

    #[test]
    fn tint_is_light_but_text_stays_readable() {
        // Nền xấu nhất cho chữ (trắng với kính tối, đen với kính sáng), đo trên Windows 11 khi chưa phủ màu
        for (t, blur, back) in [
            (&GLASS_DARK, Blur::Light, 219.0), (&GLASS_DARK, Blur::System, 146.0), (&GLASS_DARK, Blur::Acrylic, 66.0),
            (&GLASS_LIGHT, Blur::Light, 7.0), (&GLASS_LIGHT, Blur::System, 135.0), (&GLASS_LIGHT, Blur::Acrylic, 215.0),
        ] {
            let a = |s| tint_alpha(blur, s);
            assert!(a("clear") < a("normal") && a("normal") < a("frosted"), "{blur:?}");
            assert!(a("normal") < 0.45 && a("frosted") < 0.50, "{blur:?}: {} {}", a("normal"), a("frosted"));
            // Chữ phụ (mô tả, tên tab, gợi ý) cũng phải đọc được, không chỉ chữ chính
            for (s, main, sub) in [("normal", 3.0, 3.0), ("frosted", 4.5, 3.0)] {
                let k = a(s) + 0.05; // giữa cửa sổ: lớp phủ đậm dần xuống dưới
                let bg = rgb(t.bg).map(|c| back + (c - back) * k);
                for (name, fg, need) in [("text", t.text, main), ("dim", t.dim, sub), ("faint", t.faint, sub)] {
                    let (x, y) = (lum(rgb(fg)) + 0.05, lum(bg) + 0.05);
                    let c = x.max(y) / x.min(y);
                    assert!(c >= need, "{blur:?} {s} {name} light={}: {c:.2}", t.light);
                }
            }
        }
    }
}
