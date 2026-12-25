//! Đọc/ghi clipboard.
use super::{from_w, sys, w, Msg};
use std::{path::Path, sync::OnceLock};
use vut_core::store::fnv;
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
    Graphics::Gdi::{GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP},
    System::{
        DataExchange::*,
        Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
        Ole::{CF_BITMAP, CF_DIB, CF_HDROP, CF_UNICODETEXT},
    },
    UI::{Shell::{DragQueryFileW, HDROP}, WindowsAndMessaging::GetForegroundWindow},
};
use windows::core::PCWSTR;

pub const MAX_TEXT: usize = 8 * 1024 * 1024;
const MAX_PIXELS: usize = 64_000_000;

#[derive(Clone)]
pub enum Clip {
    Text(String),
    /// HTML để dán có định dạng, kèm chữ thường cho ứng dụng không nhận HTML.
    Html { html: String, text: String },
    Png(Vec<u8>),
    Files(Vec<String>),
}

pub enum Read {
    /// App khác đang giữ clipboard, thử lại sau.
    Busy,
    Nothing,
    Text(String, String),
    Files(Vec<String>, String),
    /// Ảnh đang được nén ở thread phụ, sẽ về qua `Msg::Image`.
    Pending,
}

struct Fmt { png: u32, html: u32, exclude: u32, ignore: u32, can: u32 }
fn fmts() -> &'static Fmt {
    static F: OnceLock<Fmt> = OnceLock::new();
    F.get_or_init(|| {
        let r = |s: &str| unsafe { RegisterClipboardFormatW(PCWSTR(w(s).as_ptr())) };
        Fmt {
            png: r("PNG"),
            html: r("HTML Format"),
            exclude: r("ExcludeClipboardContentFromMonitorProcessing"),
            ignore: r("Clipboard Viewer Ignore"),
            can: r("CanIncludeInClipboardHistory"),
        }
    })
}

struct Open;
impl Open {
    fn new(h: HWND) -> Option<Open> {
        unsafe { OpenClipboard(Some(h)).ok().map(|_| Open) }
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe { let _ = CloseClipboard(); }
    }
}

fn has(f: u32) -> bool {
    f != 0 && unsafe { IsClipboardFormatAvailable(f).is_ok() }
}
fn bytes(f: u32) -> Option<Vec<u8>> {
    unsafe {
        let g = HGLOBAL(GetClipboardData(f).ok()?.0);
        let n = GlobalSize(g);
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, n).to_vec();
        let _ = GlobalUnlock(g);
        Some(v)
    }
}

/// Trình quản lý mật khẩu đánh dấu bằng các format này.
fn private() -> bool {
    let f = fmts();
    has(f.exclude) || has(f.ignore) || (has(f.can) && bytes(f.can).is_some_and(|b| b.iter().take(4).all(|x| *x == 0)))
}
/// Chữ trong clipboard đang mở. None nếu trống hoặc quá dài.
fn unicode() -> Option<String> {
    let b = bytes(CF_UNICODETEXT.0 as u32)?;
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let t = String::from_utf16_lossy(&u);
    (!t.trim().is_empty() && t.len() <= MAX_TEXT).then_some(t)
}

/// App khác đang giữ clipboard.
pub struct Held;
/// Đổi mỗi khi nội dung clipboard thay đổi.
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
/// Chữ đang có trong clipboard. Bỏ qua nội dung riêng tư như `read`.
pub fn text(ignored: &[String]) -> Result<Option<String>, Held> {
    if ignored.iter().any(|a| a.eq_ignore_ascii_case(&source())) {
        return Ok(None);
    }
    let _o = Open::new(HWND::default()).ok_or(Held)?;
    Ok(if private() { None } else { unicode() })
}

pub fn read(hwnd: HWND, ignored: &[String]) -> Read {
    let f = fmts();
    let own = unsafe { GetClipboardOwner().ok() } == Some(hwnd);
    let source = if own { "Vụt".into() } else { source() };
    if ignored.iter().any(|a| a.eq_ignore_ascii_case(&source)) {
        return Read::Nothing;
    }
    let Some(_o) = Open::new(hwnd) else { return Read::Busy };
    if private() {
        return Read::Nothing;
    }
    if has(CF_HDROP.0 as u32) {
        let files = unsafe {
            GetClipboardData(CF_HDROP.0 as u32).map(|h| {
                let d = HDROP(h.0);
                (0..DragQueryFileW(d, u32::MAX, None).min(1000))
                    .map(|i| {
                        let mut b = vec![0u16; DragQueryFileW(d, i, None) as usize + 1];
                        DragQueryFileW(d, i, Some(&mut b));
                        from_w(&b)
                    })
                    .collect::<Vec<_>>()
            })
        };
        return files.ok().filter(|v| !v.is_empty()).map_or(Read::Nothing, |v| Read::Files(v, source));
    }
    if has(CF_UNICODETEXT.0 as u32) {
        return unicode().map_or(Read::Nothing, |t| Read::Text(t, source));
    }
    if own {
        return Read::Nothing; // ảnh do chính mình ghi: mục gốc đã được đưa lên đầu
    }
    let bmp = if has(CF_BITMAP.0 as u32) || has(CF_DIB.0 as u32) { bitmap() } else { None };
    // Có app chỉ đưa PNG
    let png = if bmp.is_none() && has(f.png) { bytes(f.png) } else { None };
    if bmp.is_some() || png.is_some() {
        std::thread::spawn(move || {
            let Some((bw, bh, px)) = bmp.or_else(|| flatten(&png?)) else { return };
            let hash = fnv(&px);
            if let Some(png) = encode(bw, bh, px) {
                super::send(Msg::Image { png, w: bw, h: bh, hash, source });
            }
        });
        return Read::Pending;
    }
    Read::Nothing
}

fn source() -> String {
    unsafe {
        let own = GetClipboardOwner().ok().and_then(sys::exe_name);
        own.or_else(|| sys::exe_name(GetForegroundWindow())).unwrap_or_default()
    }
}

/// RGB từ trên xuống, nhờ GDI chuẩn hoá mọi kiểu DIB.
fn bitmap() -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let h = HBITMAP(GetClipboardData(CF_BITMAP.0 as u32).ok()?.0);
        let mut b = BITMAP::default();
        if GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 {
            return None;
        }
        let (bw, bh) = (b.bmWidth, b.bmHeight);
        if bw <= 0 || bh <= 0 || bw as usize * bh as usize > MAX_PIXELS {
            return None;
        }
        let mut bi = header(bw, -bh, 32);
        let mut px = vec![0u8; bw as usize * bh as usize * 4];
        let dc = GetDC(None);
        let n = GetDIBits(dc, h, 0, bh as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        let rgb = px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0]]).collect();
        Some((bw as u32, bh as u32, rgb))
    }
}

pub fn header(w: i32, h: i32, bits: u16) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w, biHeight: h, biPlanes: 1, biBitCount: bits, biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// PNG bất kỳ → RGB8, phần trong suốt đặt trên nền trắng.
fn flatten(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(data);
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    if r.info().width as usize * r.info().height as usize > MAX_PIXELS {
        return None;
    }
    let mut buf = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut buf).ok()?;
    let over = |c: u8, a: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8;
    let px = &buf[..i.buffer_size()];
    let rgb = match i.color_type {
        png::ColorType::Rgb => px.to_vec(),
        png::ColorType::Rgba => px.chunks_exact(4).flat_map(|c| [over(c[0], c[3]), over(c[1], c[3]), over(c[2], c[3])]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|c| [*c; 3]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|c| [over(c[0], c[1]); 3]).collect(),
        _ => return None,
    };
    Some((i.width, i.height, rgb))
}

fn encode(w: u32, h: u32, rgb: Vec<u8>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut wr = e.write_header().ok()?;
    wr.write_image_data(&rgb).ok()?;
    wr.finish().ok()?;
    Some(out)
}

/// Giải nén PNG của chính mình (RGB8) → BGRA.
pub fn decode(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut r = png::Decoder::new(png).read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut buf).ok()?;
    (i.color_type == png::ColorType::Rgb).then_some(())?;
    Some((i.width, i.height, buf[..i.buffer_size()].chunks_exact(3).flat_map(|c| [c[2], c[1], c[0], 255]).collect()))
}

pub fn write(hwnd: HWND, c: &Clip) -> bool {
    let Some(_o) = Open::new(hwnd) else { return false };
    unsafe {
        if EmptyClipboard().is_err() {
            return false;
        }
        match c {
            Clip::Text(t) => put_text(t),
            Clip::Html { html, text } => {
                let mut b = vut_core::teams::cf_html(html).into_bytes();
                b.push(0);
                put(fmts().html, &b) & put_text(text)
            }
            Clip::Files(f) => {
                let mut b: Vec<u8> = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]; // DROPFILES, fWide=1
                for p in f {
                    b.extend(w(p).iter().flat_map(|c| c.to_le_bytes()));
                }
                b.extend([0, 0]);
                put(CF_HDROP.0 as u32, &b)
            }
            Clip::Png(p) => {
                let Some((iw, ih, px)) = decode(p) else { return false };
                let h = header(iw as i32, ih as i32, 32).bmiHeader;
                let mut b = std::slice::from_raw_parts(&h as *const _ as *const u8, size_of::<BITMAPINFOHEADER>()).to_vec();
                for row in px.chunks_exact(iw as usize * 4).rev() {
                    b.extend(row);
                }
                put(fmts().png, p) & put(CF_DIB.0 as u32, &b)
            }
        }
    }
}

unsafe fn put_text(t: &str) -> bool {
    let t = t.replace("\r\n", "\n").replace('\n', "\r\n");
    put(CF_UNICODETEXT.0 as u32, &w(&t).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>())
}

unsafe fn put(fmt: u32, data: &[u8]) -> bool {
    let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
    let p = GlobalLock(g) as *mut u8;
    if p.is_null() {
        return false;
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
    let _ = GlobalUnlock(g);
    if SetClipboardData(fmt, Some(HANDLE(g.0))).is_err() {
        let _ = GlobalFree(Some(g));
        return false;
    }
    true
}

pub fn existing(files: &[String]) -> Vec<String> {
    files.iter().filter(|f| Path::new(f).exists()).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};

    /// Ứng dụng nghe clipboard thường mở nó ngay sau mỗi lần ghi: chờ tới lượt.
    fn wait<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
        (0..100).find_map(|_| f().or_else(|| { std::thread::sleep(std::time::Duration::from_millis(20)); None }))
    }

    /// Ghi vào clipboard thật rồi trả lại chữ và HTML đang có. Không được panic trước khi trả lại.
    #[test]
    #[ignore]
    fn html_and_text_reach_the_real_clipboard() {
        unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), windows::core::w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
            let kinds = [fmts().html, CF_UNICODETEXT.0 as u32];
            let get = || wait(|| Open::new(h).map(|_o| kinds.map(bytes)));
            let old = get().unwrap();
            assert!(old[1].is_some(), "clipboard không có chữ: không chạy để khỏi mất nội dung đang có");
            let src = "| Tên | Giá |\n|---|---|\n| Bút | 5 |";
            let clip = Clip::Html { html: vut_core::teams::convert(src), text: src.into() };
            let ok = wait(|| write(h, &clip).then_some(()));
            let new = get();
            let read = wait(|| text(&[]).ok());
            {
                let _o = wait(|| Open::new(h)).unwrap();
                EmptyClipboard().unwrap();
                for (k, b) in kinds.iter().zip(&old) {
                    if let Some(b) = b { assert!(put(*k, b)); }
                }
            }
            let back = get().unwrap();
            let _ = DestroyWindow(h);
            assert!(ok.is_some());
            let new = new.unwrap();
            let html = String::from_utf8(new[0].clone().unwrap()).unwrap();
            let at = |k: &str| html[html.find(k).unwrap() + k.len()..][..10].parse::<usize>().unwrap();
            assert!(html[at("StartFragment:")..at("EndFragment:")].starts_with("<table"));
            assert!(html[at("StartFragment:")..at("EndFragment:")].ends_with("</table>"));
            assert_eq!(read.flatten().unwrap(), src.replace('\n', "\r\n"));
            assert_eq!(back[1], old[1]);
        }
    }
}
