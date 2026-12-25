//! Vẽ bằng Direct2D (rasterizer phần mềm, không nạp driver GPU) vào DIB rồi BitBlt.
use super::{icons::{shape, Glyph, P}, theme::Rgba};
use crate::win::{w, Pixmap};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, rc::Rc};
use windows::{
    core::{Result, PCWSTR},
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
    },
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn inset(&self, dx: f32, dy: f32) -> R { R::new(self.x + dx, self.y + dy, self.w - 2.0 * dx, self.h - 2.0 * dy) }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.right() && y >= self.y && y < self.bottom() }
    fn d2d(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() } }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font { Title, Body, Small, Label, Mid, Big, Mono, Query, Head }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Al { L, C, R }

/// Phần nhẹ, giữ suốt đời tiến trình để lần mở nào cũng nhanh.
struct Kit {
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    round: ID2D1StrokeStyle,
    fonts: RefCell<HashMap<Font, IDWriteTextFormat>>,
    ui: String,
    display: String,
    mono: String,
}
thread_local!(static KIT: RefCell<Option<Rc<Kit>>> = const { RefCell::new(None) });
fn kit() -> Result<Rc<Kit>> {
    KIT.with(|k| {
        if let Some(k) = &*k.borrow() {
            return Ok(k.clone());
        }
        let n = Rc::new(Kit::new()?);
        *k.borrow_mut() = Some(n.clone());
        Ok(n)
    })
}
/// Xem `ui::shutdown`.
pub fn release() {
    drop(KIT.take());
}
/// Gọi lúc khởi động: chỉ nạp font, chưa tạo khung vẽ nào nên chạy nền vẫn nhẹ.
pub fn warm() {
    if let Ok(k) = kit() {
        for f in [Font::Title, Font::Small, Font::Label, Font::Body] {
            k.format(f);
        }
    }
}

pub struct Painter {
    kit: Rc<Kit>,
    rt: ID2D1DCRenderTarget,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub pw: i32,
    pub ph: i32,
    /// Có kênh alpha (nền kính), chữ khử răng cưa kiểu xám.
    pub alpha: bool,
    scale: f32,
    pub bitmaps: HashMap<String, Option<ID2D1Bitmap>>,
}

/// Trộn màu `over` lên `base` với độ đậm k.
pub fn mix(base: u32, over: u32, k: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |v, s| {
        let (a, b) = ((base >> s & 255) as f32, (over >> s & 255) as f32);
        v | ((a + (b - a) * k).round() as u32) << s
    })
}

fn col(c: u32, a: f32) -> D2D1_COLOR_F {
    let f = |s: u32| ((c >> s) & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: f(16), g: f(8), b: f(0), a }
}

pub fn pick_font(dw: &IDWriteFactory, names: &[&str]) -> String {
    unsafe {
        let mut c = None;
        if dw.GetSystemFontCollection(&mut c, false).is_ok() {
            if let Some(c) = c {
                for n in names {
                    let (mut i, mut ok) = (0, false.into());
                    if c.FindFamilyName(PCWSTR(w(n).as_ptr()), &mut i, &mut ok).is_ok() && ok.as_bool() {
                        return n.to_string();
                    }
                }
            }
        }
    }
    names[0].into()
}

impl Kit {
    fn new() -> Result<Kit> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let round = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default()
                },
                None,
            )?;
            let ui = pick_font(&dw, &["Segoe UI Variable Text", "Segoe UI", "Inter", "Noto Sans"]);
            let display = pick_font(&dw, &["Segoe UI Variable Display", "Segoe UI", "Inter", "Noto Sans"]);
            let mono = pick_font(&dw, &["Cascadia Mono", "Consolas", "Noto Sans Mono", "DejaVu Sans Mono"]);
            Ok(Kit { d2d, dw, round, fonts: Default::default(), ui, display, mono })
        }
    }
    fn format(&self, f: Font) -> IDWriteTextFormat {
        self.fonts.borrow_mut().entry(f).or_insert_with(|| {
            let (fam, weight, size) = match f {
                Font::Title => (&self.ui, 400, 15.0),
                Font::Body => (&self.ui, 400, 14.0),
                Font::Small => (&self.ui, 400, 12.5),
                Font::Label => (&self.ui, 600, 12.0),
                Font::Mid => (&self.display, 600, 20.0),
                Font::Big => (&self.display, 600, 34.0),
                Font::Mono => (&self.mono, 400, 12.5),
                Font::Query => (&self.ui, 400, 20.0),
                Font::Head => (&self.display, 600, 24.0),
            };
            unsafe {
                self.dw.CreateTextFormat(PCWSTR(w(fam).as_ptr()), None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, PCWSTR(w("vi-vn").as_ptr())).expect("font")
            }
        }).clone()
    }
}

/// Độ đậm viền sáng của kính ở mép trên, hai cạnh và mép dưới.
fn rim_alpha(light: bool) -> (f32, f32, f32) {
    if light { (0.90, 0.28, 0.45) } else { (0.34, 0.06, 0.12) }
}

impl Painter {
    pub fn new(pw: i32, ph: i32, scale: f32, alpha: bool) -> Result<Painter> {
        unsafe {
            let kit = kit()?;
            let rt = kit.d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: if alpha { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE } },
                dpiX: 96.0 * scale,
                dpiY: 96.0 * scale,
                ..Default::default()
            })?;
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(screen), &crate::win::clip::header(pw, -ph, 32), DIB_RGB_COLORS, &mut bits, None, 0)?;
            ReleaseDC(None, screen);
            let old = SelectObject(dc, bmp.into());
            if alpha {
                rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            }
            Ok(Painter { kit, rt, dc, bmp, old, pw, ph, alpha, scale, bitmaps: HashMap::new() })
        }
    }

    pub fn begin(&self) {
        unsafe {
            let _ = self.rt.BindDC(self.dc, &RECT { left: 0, top: 0, right: self.pw, bottom: self.ph });
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::identity());
        }
    }
    pub fn end(&self) -> bool {
        unsafe { self.rt.EndDraw(None, None).is_ok() }
    }
    pub fn blit(&self, to: HDC) {
        unsafe { let _ = BitBlt(to, 0, 0, self.pw, self.ph, Some(self.dc), 0, 0, SRCCOPY); }
    }

    fn brush(&self, c: u32, a: f32) -> ID2D1SolidColorBrush {
        unsafe { self.rt.CreateSolidColorBrush(&col(c, a), None).expect("brush") }
    }
    /// Chuyển màu tuyến tính từ (x0,y0) tới (x1,y1).
    fn gradient(&self, a: u32, b: u32, p0: (f32, f32), p1: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let st = [D2D1_GRADIENT_STOP { position: 0.0, color: col(a, 1.0) }, D2D1_GRADIENT_STOP { position: 1.0, color: col(b, 1.0) }];
            let sc = self.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            let pr = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: p0.0, Y: p0.1 }, endPoint: Vector2 { X: p1.0, Y: p1.1 } };
            self.rt.CreateLinearGradientBrush(&pr, None, &sc).ok()
        }
    }
    pub fn fill(&self, r: R, rad: f32, c: u32, a: f32) {
        unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, &self.brush(c, a)) }
    }
    pub fn fill_grad(&self, r: R, rad: f32, a: u32, b: u32, vertical: bool) {
        let end = if vertical { (r.x, r.bottom()) } else { (r.right(), r.y) };
        match self.gradient(a, b, (r.x, r.y), end) {
            Some(g) => unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, &g) },
            None => self.fill(r, rad, a, 1.0),
        }
    }
    /// Xoá toàn khung bằng một màu (có alpha khi khung vẽ có kênh alpha).
    pub fn clear(&self, c: u32, a: f32) {
        unsafe { self.rt.Clear(Some(&col(c, a))) }
    }
    /// Chuyển màu có độ trong suốt riêng ở hai đầu.
    pub fn fill_grad_a(&self, r: R, rad: f32, a: (u32, f32), b: (u32, f32), vertical: bool) {
        let end = if vertical { (r.x, r.bottom()) } else { (r.right(), r.y) };
        unsafe {
            let st = [D2D1_GRADIENT_STOP { position: 0.0, color: col(a.0, a.1) }, D2D1_GRADIENT_STOP { position: 1.0, color: col(b.0, b.1) }];
            let Ok(sc) = self.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let pr = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: r.x, Y: r.y }, endPoint: Vector2 { X: end.0, Y: end.1 } };
            if let Ok(g) = self.rt.CreateLinearGradientBrush(&pr, None, &sc) {
                self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, &g);
            }
        }
    }
    /// Mặt kính: lớp màu mờ, ánh sáng đổ từ trên xuống, viền sáng dần lên mép trên như cạnh kính.
    pub fn glass(&self, r: R, rad: f32, tint: u32, alpha: f32, light: bool) {
        // Bám lưới pixel để viền luôn sắc, kể cả khi màn hình phóng 125%, 150%
        let snap = |v: f32| (v * self.scale).round() / self.scale;
        let (x, y) = (snap(r.x), snap(r.y));
        let r = R::new(x, y, snap(r.right()) - x, snap(r.bottom()) - y);
        self.fill(r, rad, tint, alpha);
        // Bóng sáng phủ đúng hình viên kính, chỉ phần màu là tắt dần
        self.shade(r, rad, (r.y, r.y + (r.h * 0.55).min(70.0)), &[(0.0, if light { 0.38 } else { 0.10 }), (1.0, 0.0)], None);
        self.rim(r, rad, light);
    }
    /// Viền sáng mảnh của mặt kính: ánh sáng rọi từ trên xuống nên chỉ mép trên sáng rõ, hai cạnh gần như
    /// tan vào kính, mép dưới hắt lại chút ít. Riêng mép trên có thêm quầng mờ phía trong cho kính có độ dày.
    fn rim(&self, r: R, rad: f32, light: bool) {
        let px = self.px();
        let (top, side, low) = rim_alpha(light);
        let k = (28.0 / r.h.max(1.0)).min(0.5);
        let y = (r.y, r.bottom());
        let at = |d: f32| (r.inset(d, d), (rad - d).max(0.0));
        let (g, grad) = at(px * 1.5);
        self.shade(g, grad, y, &[(0.0, top * 0.2), (k * 0.5, 0.0)], Some(px));
        let (e, erad) = at(px / 2.0);
        self.shade(e, erad, y, &[(0.0, top), (k, side), (1.0 - k, side), (1.0, low)], Some(px));
    }
    /// Độ dày nét mảnh nhất, tròn pixel.
    pub fn px(&self) -> f32 {
        self.scale.round().max(1.0) / self.scale
    }
    /// Màu trắng chuyển dọc từ y.0 tới y.1 theo các mốc (vị trí, độ đậm): tô kín, hoặc chỉ vẽ viền dày `line`.
    fn shade(&self, r: R, rad: f32, y: (f32, f32), stops: &[(f32, f32)], line: Option<f32>) {
        unsafe {
            let st: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: col(0xFFFFFF, s.1) }).collect();
            let Ok(sc) = self.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let pr = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: r.x, Y: y.0 }, endPoint: Vector2 { X: r.x, Y: y.1 } };
            let Ok(g) = self.rt.CreateLinearGradientBrush(&pr, None, &sc) else { return };
            let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad };
            match line {
                Some(w) => self.rt.DrawRoundedRectangle(&rr, &g, w, None),
                None => self.rt.FillRoundedRectangle(&rr, &g),
            }
        }
    }
    pub fn stroke(&self, r: R, rad: f32, c: Rgba) {
        let r = r.inset(0.5, 0.5);
        unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: rad, radiusY: rad }, &self.brush(c.0, c.1), 1.0, None) }
    }
    pub fn clip(&self, r: R) {
        unsafe { self.rt.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_ALIASED) }
    }
    pub fn unclip(&self) {
        unsafe { self.rt.PopAxisAlignedClip() }
    }

    fn layout(&self, s: &str, f: Font, mw: f32, mh: f32, wrap: bool) -> Option<IDWriteTextLayout> {
        unsafe {
            let u: Vec<u16> = s.encode_utf16().collect();
            let l = self.kit.dw.CreateTextLayout(&u, &self.kit.format(f), mw.max(0.0), mh.max(0.0)).ok()?;
            if !wrap {
                let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if let Ok(sign) = self.kit.dw.CreateEllipsisTrimmingSign(&l) {
                    let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &sign);
                }
            }
            Some(l)
        }
    }
    pub fn measure(&self, s: &str, f: Font) -> f32 {
        let Some(l) = self.layout(s, f, 4000.0, 100.0, false) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { let _ = l.GetMetrics(&mut m); }
        m.widthIncludingTrailingWhitespace.ceil()
    }
    /// Một dòng, căn giữa theo chiều dọc, cắt bằng "…".
    pub fn text(&self, s: &str, r: R, f: Font, c: u32, al: Al) {
        if r.w <= 2.0 || s.is_empty() {
            return;
        }
        let one: String = if s.contains(['\n', '\r', '\t']) { s.split_whitespace().collect::<Vec<_>>().join(" ") } else { s.into() };
        let Some(l) = self.layout(&one, f, r.w, r.h, false) else { return };
        unsafe {
            let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = l.SetTextAlignment(match al { Al::L => DWRITE_TEXT_ALIGNMENT_LEADING, Al::C => DWRITE_TEXT_ALIGNMENT_CENTER, Al::R => DWRITE_TEXT_ALIGNMENT_TRAILING });
            self.rt.DrawTextLayout(Vector2 { X: r.x, Y: r.y }, &l, &self.brush(c, 1.0), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }
    /// Đoạn văn nhiều dòng, xuống dòng tự động, cắt theo khung.
    pub fn para(&self, s: &str, r: R, f: Font, c: u32) {
        let Some(l) = self.layout(s, f, r.w, r.h, true) else { return };
        self.clip(r);
        unsafe {
            let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK);
            let _ = l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, 20.0, 15.0);
            self.rt.DrawTextLayout(Vector2 { X: r.x, Y: r.y }, &l, &self.brush(c, 1.0), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        self.unclip();
    }

    pub fn glyph(&self, g: Glyph, x: f32, y: f32, size: f32, c: u32) {
        let k = size / 20.0;
        let p = |a: f32, b: f32| Vector2 { X: x + a * k, Y: y + b * k };
        let b = self.brush(c, 1.0);
        let sw = (1.5 * k).max(1.2);
        unsafe {
            for s in shape(g) {
                match *s {
                    P::L(pts) => pts.windows(2).for_each(|q| self.rt.DrawLine(p(q[0].0, q[0].1), p(q[1].0, q[1].1), &b, sw, &self.kit.round)),
                    P::R(rx, ry, rw, rh, rr) => {
                        let rect = R::new(x + rx * k, y + ry * k, rw * k, rh * k).d2d();
                        self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: rr * k, radiusY: rr * k }, &b, sw, None)
                    }
                    P::C(cx, cy, r) => self.rt.DrawEllipse(&D2D1_ELLIPSE { point: p(cx, cy), radiusX: r * k, radiusY: r * k }, &b, sw, None),
                    P::D(cx, cy, r) => self.rt.FillEllipse(&D2D1_ELLIPSE { point: p(cx, cy), radiusX: r * k, radiusY: r * k }, &b),
                    P::A(cx, cy, r, a0, a1) => self.arc(p(cx, cy), r * k, a0, a1, &b, sw),
                }
            }
        }
    }
    /// Cung tròn bằng các đoạn ngắn, đầu nét tròn nên không thấy khớp nối.
    unsafe fn arc(&self, c: Vector2, r: f32, a0: f32, a1: f32, b: &ID2D1SolidColorBrush, sw: f32) {
        let at = |a: f32| Vector2 { X: c.X + r * a.to_radians().cos(), Y: c.Y + r * a.to_radians().sin() };
        let n = ((a1 - a0) / 9.0).ceil().max(1.0);
        for i in 0..n as i32 {
            let k = |i: i32| a0 + (a1 - a0) * i as f32 / n;
            self.rt.DrawLine(at(k(i)), at(k(i + 1)), b, sw, &self.kit.round);
        }
    }
    /// Dấu hiệu của Vụt: ba vệt xiên lao về phải.
    pub fn mark(&self, x: f32, y: f32, size: f32, c: u32) {
        let k = size / 20.0;
        unsafe {
            for (x0, y0, len, a) in [(7.0, 4.2, 10.0, 1.0), (2.0, 10.0, 12.0, 1.0), (5.0, 15.8, 6.0, 0.55)] {
                let p = |a: f32, b: f32| Vector2 { X: x + a * k, Y: y + b * k };
                self.rt.DrawLine(p(x0, y0), p(x0 + len, y0), &self.brush(c, a), 3.4 * k, &self.kit.round);
            }
        }
    }

    pub fn put_bitmap(&mut self, key: String, p: Option<Pixmap>) {
        let b = p.and_then(|p| unsafe {
            let pr = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            self.rt.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.bgra.as_ptr() as _), p.w * 4, &pr).ok()
        });
        self.bitmaps.insert(key, b);
    }
    /// Vẽ vừa khung, giữ tỉ lệ, không phóng to. Trả về khung thực tế.
    pub fn bitmap(&self, b: &ID2D1Bitmap, r: R, rad: f32) -> R {
        unsafe {
            let s = b.GetSize();
            let k = (r.w / s.width).min(r.h / s.height).min(1.0);
            let (bw, bh) = (s.width * k, s.height * k);
            let snap = |v: f32| (v * self.scale).round() / self.scale;
            let t = R::new(snap(r.x + (r.w - bw) / 2.0), snap(r.y + (r.h - bh) / 2.0), bw, bh);
            if rad > 0.0 {
                let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: t.x, M32: t.y };
                let pr = D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: m };
                if let Ok(br) = self.rt.CreateBitmapBrush(b, None, Some(&pr)) {
                    br.SetInterpolationMode(D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
                    self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: t.d2d(), radiusX: rad, radiusY: rad }, &br);
                    return t;
                }
            }
            self.rt.DrawBitmap(b, Some(&t.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            t
        }
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
