//! config.ini: mỗi dòng `khoá=giá trị`. Khoá lạ được giữ nguyên khi ghi lại.
use std::{collections::BTreeMap, fs, path::PathBuf};

pub struct Config {
    path: PathBuf,
    kv: BTreeMap<String, String>,
}

impl Config {
    pub fn load(path: PathBuf) -> Config {
        let kv = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();
        Config { path, kv }
    }
    pub fn get<'a>(&'a self, k: &str, default: &'a str) -> &'a str {
        self.kv.get(k).map_or(default, |s| s)
    }
    pub fn has(&self, k: &str) -> bool {
        self.kv.contains_key(k)
    }
    pub fn flag(&self, k: &str, default: bool) -> bool {
        self.kv.get(k).map_or(default, |v| v == "1" || v == "true")
    }
    pub fn int(&self, k: &str, default: i64) -> i64 {
        self.kv.get(k).and_then(|v| v.parse().ok()).unwrap_or(default)
    }
    /// Các khoá bắt đầu bằng `p`: (phần còn lại của khoá, giá trị).
    pub fn prefix<'a>(&'a self, p: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.kv.iter().filter_map(move |(k, v)| Some((k.strip_prefix(p)?, v.as_str())))
    }
    pub fn set(&mut self, k: &str, v: &str) {
        self.kv.insert(k.into(), v.into());
        self.save();
    }
    pub fn remove(&mut self, k: &str) {
        if self.kv.remove(k).is_some() {
            self.save();
        }
    }
    fn save(&self) {
        let s: String = self.kv.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let _ = write_atomic(&self.path, s.as_bytes());
    }
}

/// Ghi ra file tạm rồi rename, mất điện giữa chừng không hỏng file cũ.
pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)
}
