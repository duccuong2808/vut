//! Danh sách ứng dụng gỡ được: lọc mục trong registry và tách lệnh gỡ của từng mục.
//! Phần đọc registry và gói Store nằm ở `win/packages.rs`.
use crate::search::fold;

/// Một khoá con của `…\CurrentVersion\Uninstall`, chép nguyên từ registry.
#[derive(Default, Clone)]
pub struct Raw {
    /// Nhánh registry, để hai mục trùng tên khoá vẫn có khoá riêng.
    pub hive: &'static str,
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub command: String,
    pub icon: String,
    pub location: String,
    pub size_kb: u32,
    pub msi: bool,
    pub system: bool,
    pub no_remove: bool,
    /// Tên hoặc khoá của ứng dụng mẹ: có nghĩa đây là bản cập nhật.
    pub parent: String,
    pub release: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// Trình gỡ gốc của ứng dụng.
    Run { exe: String, args: String },
    /// Gói Store, theo tên đầy đủ.
    Store(String),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub folded: String,
    pub version: String,
    pub publisher: String,
    /// File chứa icon, hoặc `shell:AppsFolder\…`.
    pub icon: Option<String>,
    pub location: String,
    /// Byte, 0 = không rõ.
    pub size: u64,
    pub how: How,
}

impl Entry {
    /// None: mục không dành cho người dùng gỡ, hoặc không có cách gỡ.
    pub fn from_raw(r: Raw) -> Option<Entry> {
        let name = r.name.trim();
        let update = ["update", "hotfix", "security update", "service pack"].contains(&r.release.trim().to_lowercase().as_str());
        if name.is_empty() || r.system || r.no_remove || !r.parent.trim().is_empty() || update {
            return None;
        }
        // Mục MSI hay ghi "/I{…}" (mở trình sửa/cài lại); gỡ thì luôn là /X
        let (exe, args) = if r.msi && is_guid(&r.id) { ("msiexec.exe".into(), format!("/X{}", r.id)) } else { split_command(&r.command)? };
        Some(Entry {
            key: format!("uninst:{}:{}", r.hive, r.id),
            folded: fold(name),
            name: name.into(),
            version: r.version.trim().into(),
            publisher: r.publisher.trim().into(),
            icon: icon_path(&r.icon),
            location: r.location.trim().trim_matches('"').into(),
            size: r.size_kb as u64 * 1024,
            how: How::Run { exe, args },
        })
    }
    /// Tên kèm phiên bản, không lặp lại phiên bản đã có sẵn trong tên.
    pub fn label(&self) -> String {
        // "14.50.35719" trong tên và "14.50.35719.0" trong registry là một
        let v = self.version.trim_end_matches(".0");
        if v.is_empty() || self.name.contains(v) { self.name.clone() } else { format!("{} {}", self.name, self.version) }
    }
}

fn is_guid(s: &str) -> bool {
    s.len() == 38 && s.starts_with('{') && s.ends_with('}') && s[1..37].chars().enumerate().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// Tách "chương trình" và "tham số". Đường dẫn có dấu cách mà không có ngoặc kép vẫn tách đúng.
pub fn split_command(s: &str) -> Option<(String, String)> {
    let s = s.trim();
    let (exe, args) = if let Some(r) = s.strip_prefix('"') {
        r.split_once('"')?
    } else {
        let path = s.as_bytes().get(1) == Some(&b':') || s.starts_with("\\\\");
        // ASCII nên vị trí byte không đổi
        let low = s.to_ascii_lowercase();
        let end = [".exe", ".cmd", ".bat", ".com"].iter().filter(|_| path).flat_map(|e| low.match_indices(*e).map(|(i, m)| i + m.len()))
            .filter(|i| low[*i..].chars().next().is_none_or(char::is_whitespace)).min();
        s.split_at(end.or_else(|| s.find(char::is_whitespace)).unwrap_or(s.len()))
    };
    (!exe.trim().is_empty()).then(|| (exe.trim().into(), args.trim().into()))
}

/// `DisplayIcon` có dạng `"C:\a.exe",0`.
fn icon_path(s: &str) -> Option<String> {
    let s = s.trim();
    let p = match s.strip_prefix('"') {
        Some(r) => r.split('"').next().unwrap_or(""),
        None => s.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(s, |(p, _)| p),
    };
    Some(p.trim().to_string()).filter(|p| !p.is_empty())
}

/// Xếp theo tên, bỏ mục lặp (cùng một ứng dụng ghi ở cả nhánh 32 và 64 bit).
pub fn tidy(mut v: Vec<Entry>) -> Vec<Entry> {
    v.sort_by(|a, b| (&a.folded, &a.version).cmp(&(&b.folded, &b.version)));
    v.dedup_by(|a, b| a.folded == b.folded && a.version == b.version && a.how == b.how);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "{0B9129DE-4A3E-46D2-9B0A-E9A4A9421B32}";
    fn raw() -> Raw {
        Raw { hive: "m64", id: "App".into(), name: "App".into(), version: "1.2".into(), command: "\"C:\\A B\\un.exe\" /x".into(), ..Default::default() }
    }
    fn cmd(s: &str) -> (String, String) {
        split_command(s).unwrap()
    }
    fn pair(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn commands_split_like_windows_runs_them() {
        assert_eq!(cmd(r#""C:\Program Files\7-Zip\Uninstall.exe""#), pair(r"C:\Program Files\7-Zip\Uninstall.exe", ""));
        assert_eq!(cmd(r#""C:\D\Docker Desktop Installer.exe" "uninstall""#), pair(r"C:\D\Docker Desktop Installer.exe", r#""uninstall""#));
        assert_eq!(cmd(r"C:\Program Files\My App\unins.exe /S /D=C:\x.exe"), pair(r"C:\Program Files\My App\unins.exe", r"/S /D=C:\x.exe"));
        assert_eq!(cmd(r#"C:\WINDOWS\system32\sdbinst.exe -u "C:\a b.sdb""#), pair(r"C:\WINDOWS\system32\sdbinst.exe", r#"-u "C:\a b.sdb""#));
        assert_eq!(cmd("winget uninstall --product-code X_8wek"), pair("winget", "uninstall --product-code X_8wek"));
        assert_eq!(cmd(r#"powershell -c "& 'C:\u\uninstall.ps1'" -ExecutionPolicy Bypass"#), pair("powershell", r#"-c "& 'C:\u\uninstall.ps1'" -ExecutionPolicy Bypass"#));
        assert_eq!(cmd(r#"RunDll32 C:\x\ctor.dll,Launch "C:\y\Setup.exe" -un"#).0, "RunDll32");
        assert_eq!(cmd(r"C:\Ứng dụng\gỡ bỏ.EXE /x"), pair(r"C:\Ứng dụng\gỡ bỏ.EXE", "/x"));
        for bad in ["", "   ", "\"\"", "\"C:\\không đóng ngoặc.exe"] {
            assert_eq!(split_command(bad), None, "{bad:?}");
        }
    }
    #[test]
    fn msi_entries_always_remove() {
        let e = Entry::from_raw(Raw { msi: true, id: GUID.into(), command: format!("MsiExec.exe /I{GUID}"), ..raw() }).unwrap();
        assert_eq!(e.how, How::Run { exe: "msiexec.exe".into(), args: format!("/X{GUID}") });
        // Khoá không phải GUID thì giữ lệnh ứng dụng tự ghi
        let e = Entry::from_raw(Raw { msi: true, ..raw() }).unwrap();
        assert_eq!(e.how, How::Run { exe: r"C:\A B\un.exe".into(), args: "/x".into() });
    }
    #[test]
    fn hides_what_users_should_not_remove() {
        assert!(Entry::from_raw(raw()).is_some());
        for r in [
            Raw { name: " ".into(), ..raw() },
            Raw { system: true, ..raw() },
            Raw { no_remove: true, ..raw() },
            Raw { parent: "Office".into(), ..raw() },
            Raw { release: "Security Update".into(), ..raw() },
            Raw { command: String::new(), ..raw() },
        ] {
            assert!(Entry::from_raw(r).is_none());
        }
    }
    #[test]
    fn icons_and_labels() {
        assert_eq!(icon_path(r"C:\a, b\x.exe,0").as_deref(), Some(r"C:\a, b\x.exe"));
        assert_eq!(icon_path(r#""C:\a\x.exe",-101"#).as_deref(), Some(r"C:\a\x.exe"));
        assert_eq!(icon_path(r"C:\a, b\x.ico").as_deref(), Some(r"C:\a, b\x.ico"));
        assert_eq!(icon_path(" "), None);
        assert_eq!(Entry::from_raw(raw()).unwrap().label(), "App 1.2");
        assert_eq!(Entry::from_raw(Raw { name: "App 1.2 (x64)".into(), ..raw() }).unwrap().label(), "App 1.2 (x64)");
        assert_eq!(Entry::from_raw(Raw { name: "App 1.2".into(), version: "1.2.0".into(), ..raw() }).unwrap().label(), "App 1.2");
        assert_eq!(Entry::from_raw(Raw { version: "3.0".into(), ..raw() }).unwrap().label(), "App 3.0");
        assert_eq!(Entry::from_raw(Raw { version: String::new(), ..raw() }).unwrap().label(), "App");
    }
    #[test]
    fn duplicates_collapse_but_versions_stay() {
        let e = |r| Entry::from_raw(r).unwrap();
        let v = tidy(vec![e(Raw { name: "Zed".into(), ..raw() }), e(raw()), e(Raw { hive: "m32", ..raw() }), e(Raw { version: "2".into(), ..raw() })]);
        assert_eq!(v.iter().map(Entry::label).collect::<Vec<_>>(), ["App 1.2", "App 2", "Zed 1.2"]);
    }
}
