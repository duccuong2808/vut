//! Ứng dụng đã cài: đọc các khoá Uninstall trong registry, liệt kê và gỡ gói Store.
use super::{shell, sys, w};
use std::collections::HashMap;
use vut_core::{search::fold, uninstall::{tidy, Entry, How, Raw}};
use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    ApplicationModel::{Package, PackageSignatureKind},
    Management::Deployment::PackageManager,
    Win32::{Foundation::ERROR_SUCCESS, System::{Com::{CoInitializeEx, COINIT_MULTITHREADED}, Registry::*}},
};

const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
/// Gỡ được về mặt kỹ thuật, nhưng mất rồi thì rất khó lấy lại.
const KEEP: [&str; 3] = ["Microsoft.WindowsStore", "Microsoft.DesktopAppInstaller", "Microsoft.SecHealthUI"];

/// Chạy ở thread phụ (đã gọi `shell::com`).
pub fn scan() -> Vec<Entry> {
    let mut v: Vec<Entry> = [("m64", HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), ("m32", HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), ("user", HKEY_CURRENT_USER, REG_SAM_FLAGS(0))]
        .into_iter().flat_map(|(hive, root, view)| desktop(hive, root, view)).filter_map(Entry::from_raw).collect();
    v.extend(store().unwrap_or_default());
    tidy(v)
}

/// (tên, nhà phát hành) của mọi mục đã cài, không lọc. Chỉ đọc hai giá trị nên nhanh, gọi được ở UI thread.
pub fn names() -> Vec<(String, String)> {
    let mut out = vec![];
    for (root, view) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, REG_SAM_FLAGS(0))] {
        each(root, view, |h, id| {
            let s = |name: &str| sys::reg_text(h, id, name).unwrap_or_default();
            out.push((s("DisplayName"), s("Publisher")));
        });
    }
    out
}

/// Gọi `f` cho từng khoá con của `KEY`.
fn each(root: HKEY, view: REG_SAM_FLAGS, mut f: impl FnMut(HKEY, &str)) {
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(w(KEY).as_ptr()), None, KEY_READ | view, &mut h) != ERROR_SUCCESS {
            return;
        }
        for i in 0.. {
            let mut b = [0u16; 256]; // tên khoá dài tối đa 255 ký tự
            let mut n = b.len() as u32;
            if RegEnumKeyExW(h, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            f(h, &String::from_utf16_lossy(&b[..n as usize]));
        }
        let _ = RegCloseKey(h);
    }
}

fn desktop(hive: &'static str, root: HKEY, view: REG_SAM_FLAGS) -> Vec<Raw> {
    let mut out = vec![];
    each(root, view, |h, id| {
        let s = |name: &str| sys::reg_text(h, id, name).unwrap_or_default();
        let d = |name: &str| sys::reg_number(h, id, name).unwrap_or(0);
        out.push(Raw {
            hive,
            name: s("DisplayName"),
            version: s("DisplayVersion"),
            publisher: s("Publisher"),
            command: s("UninstallString"),
            icon: s("DisplayIcon"),
            location: s("InstallLocation"),
            size_kb: d("EstimatedSize"),
            msi: d("WindowsInstaller") == 1,
            system: d("SystemComponent") == 1,
            no_remove: d("NoRemove") == 1,
            parent: s("ParentKeyName") + &s("ParentDisplayName"),
            release: s("ReleaseType"),
            id: id.into(),
        });
    });
    out
}

/// Gói Store của tài khoản này, chỉ những gói có biểu tượng trong Start.
fn store() -> windows::core::Result<Vec<Entry>> {
    let mut apps: HashMap<String, String> = HashMap::new();
    for (_, id) in shell::apps_folder()? {
        if let Some((family, _)) = id.split_once('!') {
            apps.entry(family.to_string()).or_insert(id);
        }
    }
    let all = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
    Ok(all.into_iter().filter_map(|p| package(&p, &apps).ok().flatten()).collect())
}

fn package(p: &Package, apps: &HashMap<String, String>) -> windows::core::Result<Option<Entry>> {
    let id = p.Id()?;
    let family = id.FamilyName()?.to_string();
    let Some(aumid) = apps.get(&family) else { return Ok(None) };
    // Gói "vỏ" đi kèm ứng dụng desktop (VS Code, Zed…): gỡ nó không gỡ được ứng dụng
    let shell_only = p.EffectiveExternalPath().is_ok_and(|s| !s.is_empty());
    if p.IsFramework()? || shell_only || p.SignatureKind()? == PackageSignatureKind::System || KEEP.contains(&id.Name()?.to_string().as_str()) {
        return Ok(None);
    }
    let (name, v) = (p.DisplayName()?.to_string(), id.Version()?);
    Ok(Some(Entry {
        key: format!("uninst:store:{family}"),
        folded: fold(&name),
        name,
        version: format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision),
        publisher: p.PublisherDisplayName().map(|s| s.to_string()).unwrap_or_default(),
        icon: Some(format!("shell:AppsFolder\\{aumid}")),
        location: String::new(),
        size: 0,
        how: How::Store(id.FullName()?.to_string()),
    }))
}

/// Gỡ gói Store ở thread phụ; kết quả về qua `Msg::Removed`.
pub fn remove(full_name: String, name: String) {
    std::thread::spawn(move || {
        // Chờ kết quả bằng `get()` nên phải ở MTA
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let r = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full_name))).and_then(|o| o.get());
        let ok = r.and_then(|r| r.ExtendedErrorCode()).is_ok_and(|c| c.is_ok());
        super::send(super::Msg::Removed(name, ok));
    });
}

#[cfg(test)]
mod tests {
    /// In danh sách thật của máy để đối chiếu: `cargo test --bin vut -- --ignored --nocapture lists_this_pc`.
    #[test]
    #[ignore]
    fn lists_this_pc() {
        super::shell::com();
        let t = std::time::Instant::now();
        let v = super::scan();
        println!("{} mục, {:?}", v.len(), t.elapsed());
        for e in &v {
            println!("{} | {} | {} | {:?} | {:?}", e.label(), e.publisher, e.size, e.how, e.icon);
        }
        assert!(!v.is_empty());
    }
}
