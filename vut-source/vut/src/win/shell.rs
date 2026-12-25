//! Danh sách ứng dụng, icon và mở file/app/URL.
use super::{clip::header, from_w, w, Pixmap};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::mpsc};
use vut_core::search::fold;
use windows::{
    core::{Interface, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, SIZE},
        Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, DIB_RGB_COLORS, HBITMAP},
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO, SW_HIDE, SW_SHOWNORMAL}},
    },
};

#[derive(Clone)]
pub struct App {
    pub name: String,
    pub folded: String,
    /// AppUserModelID trong shell:AppsFolder (có cả app Store).
    pub aumid: Option<String>,
    pub lnk: Option<PathBuf>,
}

impl App {
    /// Khoá ổn định để đếm số lần dùng và ghim.
    pub fn key(&self) -> String {
        format!("app:{}", self.folded)
    }
    pub fn target(&self) -> String {
        match (&self.aumid, &self.lnk) {
            (Some(a), _) => format!("shell:AppsFolder\\{a}"),
            (_, Some(l)) => l.to_string_lossy().into_owned(),
            _ => String::new(),
        }
    }
}

pub fn com() {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
}

fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub fn folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(|p| PathBuf::from(take(p))) }
}

/// Chạy ở thread phụ.
pub fn scan_apps() -> Vec<App> {
    let mut by: HashMap<String, App> = HashMap::new();
    let junk = ["uninstall", "go cai dat", "readme", "release notes", "license"];
    let mut add = |name: String, aumid: Option<String>, lnk: Option<PathBuf>| {
        let folded = fold(&name);
        if name.is_empty() || junk.iter().any(|j| folded.contains(j)) {
            return;
        }
        let a = by.entry(folded.clone()).or_insert(App { name, folded, aumid: None, lnk: None });
        a.aumid = a.aumid.take().or(aumid);
        a.lnk = a.lnk.take().or(lnk);
    };
    for (n, id) in apps_folder().unwrap_or_default() {
        if !id.starts_with("http") {
            add(n, Some(id), None);
        }
    }
    for root in [&FOLDERID_Programs, &FOLDERID_CommonPrograms] {
        if let Some(d) = folder(root) {
            let mut found = vec![];
            walk(&d, 0, &mut found);
            for p in found {
                add(p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), None, Some(p));
            }
        }
    }
    let mut v: Vec<App> = by.into_values().collect();
    v.sort_by(|a, b| a.folded.cmp(&b.folded));
    v
}

/// (tên hiển thị, AppUserModelID) của mọi mục trong Start.
pub fn apps_folder() -> windows::core::Result<Vec<(String, String)>> {
    unsafe {
        let f: IShellItem = SHCreateItemFromParsingName(PCWSTR(w("shell:AppsFolder").as_ptr()), None)?;
        let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut it = [None];
            let mut n = 0;
            let _ = e.Next(&mut it, Some(&mut n));
            let Some(i) = it[0].take().filter(|_| n == 1) else { break };
            if let (Ok(a), Ok(b)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) {
                out.push((take(a), take(b)));
            }
        }
        Ok(out)
    }
}

fn walk(d: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = f.path();
        if f.file_type().is_ok_and(|t| t.is_dir()) {
            if depth < 5 {
                walk(&p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            out.push(p);
        }
    }
}

pub fn icon(target: &str, px: i32) -> Option<Pixmap> {
    unsafe { modern_icon(target, px).or_else(|| classic_icon(target)) }
}
unsafe fn modern_icon(target: &str, px: i32) -> Option<Pixmap> {
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(w(target).as_ptr()), None).ok()?;
    let h = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
    let p = pixmap(h);
    let _ = DeleteObject(h.into());
    p.filter(|p| p.w >= 8)
}
/// Dự phòng 32×32 cho file/lnk.
unsafe fn classic_icon(path: &str) -> Option<Pixmap> {
    let mut i = SHFILEINFOW::default();
    SHGetFileInfoW(PCWSTR(w(path).as_ptr()), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON);
    if i.hIcon.is_invalid() {
        return None;
    }
    let mut ii = ICONINFO::default();
    let ok = GetIconInfo(i.hIcon, &mut ii).is_ok();
    let mut p = if ok && !ii.hbmColor.is_invalid() { pixmap(ii.hbmColor) } else { None };
    if let Some(p) = &mut p {
        // HICON dùng alpha thường, Direct2D cần premultiplied
        for c in p.bgra.chunks_exact_mut(4) {
            let a = c[3] as u32;
            (0..3).for_each(|k| c[k] = (c[k] as u32 * a / 255) as u8);
        }
    }
    if ok {
        let _ = DeleteObject(ii.hbmColor.into());
        let _ = DeleteObject(ii.hbmMask.into());
    }
    let _ = DestroyIcon(i.hIcon);
    p
}

unsafe fn pixmap(h: HBITMAP) -> Option<Pixmap> {
    let mut b = BITMAP::default();
    GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
    let (bw, bh) = (b.bmWidth, b.bmHeight.abs());
    if bw <= 0 || bh <= 0 || bw > 1024 || bh > 1024 {
        return None;
    }
    let mut bi = header(bw, -bh, 32);
    let mut px = vec![0u8; (bw * bh * 4) as usize];
    let dc = GetDC(None);
    let n = GetDIBits(dc, h, 0, bh as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if n == 0 {
        return None;
    }
    if px.chunks_exact(4).all(|c| c[3] == 0) {
        px.chunks_exact_mut(4).for_each(|c| c[3] = 255); // icon cũ không có alpha
    }
    // Ảnh gần như trong suốt: coi như không có icon để hiện hình thay thế
    if px.chunks_exact(4).filter(|c| c[3] > 16).count() * 50 < (bw * bh) as usize {
        return None;
    }
    Some(Pixmap { w: bw as u32, h: bh as u32, bgra: px })
}

fn exec(verb: &str, file: &str, args: &str, hide: bool) -> bool {
    let (v, f, a) = (w(verb), w(file), w(args));
    unsafe {
        let r = ShellExecuteW(None::<HWND>, PCWSTR(v.as_ptr()), PCWSTR(f.as_ptr()), if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) }, None, if hide { SW_HIDE } else { SW_SHOWNORMAL });
        r.0 as isize > 32
    }
}
pub fn open(target: &str) -> bool {
    exec("open", target, "", false)
}
pub fn run_as_admin(target: &str) -> bool {
    exec("runas", target, "", false)
}
/// Chạy chương trình kèm tham số; Windows tự hỏi quyền quản trị nếu nó cần.
pub fn run(exe: &str, args: &str) -> bool {
    exec("open", exe, args, false)
}
pub fn run_hidden(exe: &str, args: &str) -> bool {
    exec("open", exe, args, true)
}
pub fn reveal(path: &str) -> bool {
    exec("open", "explorer.exe", &format!("/select,\"{path}\""), false)
}
pub fn lnk_target(lnk: &Path) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(PCWSTR(w(&lnk.to_string_lossy()).as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(from_w(&b)).filter(|s| !s.is_empty())
    }
}
/// Xoá vào Thùng rác.
pub fn recycle(path: &Path) -> bool {
    let mut from = w(&path.to_string_lossy());
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0) as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

/// Thread nạp icon/ảnh, chỉ sống khi cửa sổ đang mở.
pub struct Loader(mpsc::Sender<(String, Job)>);
pub type Job = Box<dyn FnOnce() -> Option<Pixmap> + Send>;
impl Loader {
    pub fn new() -> Loader {
        let (tx, rx) = mpsc::channel::<(String, Job)>();
        std::thread::spawn(move || {
            com();
            for (k, j) in rx {
                super::send(super::Msg::Pix(k, j()));
            }
            unsafe { CoUninitialize() };
        });
        Loader(tx)
    }
    pub fn load(&self, key: String, j: Job) {
        let _ = self.0.send((key, j));
    }
}

/// Thu nhỏ bằng trung bình ô, đủ cho ảnh xem trước.
pub fn shrink(w: u32, h: u32, px: Vec<u8>, max: u32) -> Pixmap {
    let k = w.max(h).div_ceil(max).max(1);
    if k == 1 {
        return Pixmap { w, h, bgra: px };
    }
    let (nw, nh) = ((w / k).max(1), (h / k).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let mut s = [0u32; 4];
            let mut n = 0;
            for yy in y * k..((y + 1) * k).min(h) {
                for xx in x * k..((x + 1) * k).min(w) {
                    let i = ((yy * w + xx) * 4) as usize;
                    (0..4).for_each(|c| s[c] += px[i + c] as u32);
                    n += 1;
                }
            }
            out.extend(s.map(|v| (v / n) as u8));
        }
    }
    Pixmap { w: nw, h: nh, bgra: out }
}
