//! Lịch sử clipboard: log ghi nối tiếp, mã hoá từng bản ghi bằng XChaCha20-Poly1305.
//! Ảnh và text dài nằm ở `blobs/<id>`, chỉ đọc khi cần nên RAM không phình theo lịch sử.
use chacha20poly1305::{aead::Aead, KeyInit, XChaCha20Poly1305, XNonce};
use std::{fs, io::Write, path::PathBuf};

pub const INLINE_TEXT: usize = 16 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Image { w: u32, h: u32 },
    Files,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub time: i64,
    pub kind: Kind,
    /// Text đầy đủ, hoặc phần đầu nếu `blob`; danh sách đường dẫn cách nhau bằng \n với Files.
    pub text: String,
    pub source: String,
    pub size: u64,
    pub blob: bool,
    pub pinned: bool,
    pub hash: u64,
}

pub struct New<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub source: &'a str,
    pub blob: Option<&'a [u8]>,
    pub hash: u64,
    pub size: u64,
}

#[derive(Clone)]
pub struct Vault {
    cipher: XChaCha20Poly1305,
    rng: fn(&mut [u8]),
}

impl Vault {
    pub fn new(key: &[u8; 32], rng: fn(&mut [u8])) -> Vault {
        Vault { cipher: XChaCha20Poly1305::new(key.into()), rng }
    }
    fn seal(&self, data: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; 24];
        (self.rng)(&mut nonce);
        let mut out = nonce.to_vec();
        out.extend(self.cipher.encrypt(XNonce::from_slice(&nonce), data).expect("encrypt"));
        out
    }
    fn open(&self, data: &[u8]) -> Option<Vec<u8>> {
        let (n, c) = data.split_at_checked(24)?;
        self.cipher.decrypt(XNonce::from_slice(n), c).ok()
    }
}

/// Đọc blob được từ thread khác, không đụng tới Store.
#[derive(Clone)]
pub struct BlobReader {
    dir: PathBuf,
    vault: Vault,
}
impl BlobReader {
    pub fn read(&self, id: u64) -> Option<Vec<u8>> {
        self.vault.open(&fs::read(self.dir.join(format!("{id:x}"))).ok()?)
    }
}

pub struct Store {
    dir: PathBuf,
    vault: Vault,
    /// Mới nhất ở cuối.
    pub entries: Vec<Entry>,
    next: u64,
    pub max: usize,
    pub days: i64,
}

pub fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

impl Store {
    pub fn open(dir: PathBuf, vault: Vault, max: usize, days: i64, now: i64) -> Store {
        let _ = fs::create_dir_all(dir.join("blobs"));
        let mut s = Store { dir, vault, entries: vec![], next: 1, max, days };
        let data = fs::read(s.log()).unwrap_or_default();
        let (mut p, mut ops) = (0, 0);
        while let Some(len) = data.get(p..p + 4) {
            let len = u32::from_le_bytes(len.try_into().unwrap()) as usize;
            let Some(rec) = data.get(p + 4..p + 4 + len) else { break }; // đuôi ghi dở
            if let Some(op) = s.vault.open(rec) {
                s.apply(&op);
            }
            p += 4 + len;
            ops += 1;
        }
        s.prune(now);
        if ops > s.entries.len() * 2 + 50 || p != data.len() {
            s.compact();
        }
        s.sweep_blobs();
        s
    }
    fn log(&self) -> PathBuf {
        self.dir.join("history.log")
    }
    pub fn blobs(&self) -> BlobReader {
        BlobReader { dir: self.dir.join("blobs"), vault: self.vault.clone() }
    }
    fn blob_path(&self, id: u64) -> PathBuf {
        self.dir.join("blobs").join(format!("{id:x}"))
    }
    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
    pub fn full_text(&self, e: &Entry) -> String {
        if e.blob && e.kind == Kind::Text {
            if let Some(b) = self.blobs().read(e.id) {
                return String::from_utf8_lossy(&b).into_owned();
            }
        }
        e.text.clone()
    }

    /// Trùng nội dung thì đưa mục cũ lên đầu thay vì thêm mới.
    pub fn add(&mut self, n: New, now: i64) -> u64 {
        let same = |e: &Entry| e.hash == n.hash && e.size == n.size && std::mem::discriminant(&e.kind) == std::mem::discriminant(&n.kind);
        if let Some(id) = self.entries.iter().find(|e| same(e)).map(|e| e.id) {
            self.write(&op_u64s(2, &[id, now as u64]));
            return id;
        }
        let id = self.next;
        let mut e = Entry {
            id, time: now, kind: n.kind, text: n.text.into(), source: n.source.into(),
            size: n.size, blob: n.blob.is_some(), pinned: false, hash: n.hash,
        };
        let mut blob = n.blob;
        if n.kind == Kind::Text && n.text.len() > INLINE_TEXT {
            let mut cut = INLINE_TEXT;
            while !n.text.is_char_boundary(cut) {
                cut -= 1;
            }
            e.text.truncate(cut);
            e.text.shrink_to_fit();
            e.blob = true;
            blob = Some(n.text.as_bytes());
        }
        if let Some(b) = blob {
            if fs::write(self.blob_path(id), self.vault.seal(b)).is_err() {
                return 0;
            }
        }
        self.write(&encode(&e));
        self.prune(now);
        id
    }
    /// Đưa lên đầu như vừa copy.
    pub fn touch(&mut self, id: u64, now: i64) {
        self.write(&op_u64s(2, &[id, now as u64]));
    }
    pub fn delete(&mut self, id: u64) {
        self.write(&op_u64s(3, &[id]));
        let _ = fs::remove_file(self.blob_path(id));
    }
    pub fn pin(&mut self, id: u64, on: bool) {
        self.write(&op_u64s(4, &[id, on as u64]));
    }
    /// Xoá tất cả trừ mục đã ghim.
    pub fn clear(&mut self) {
        self.entries.retain(|e| e.pinned);
        self.compact();
        self.sweep_blobs();
    }
    pub fn prune(&mut self, now: i64) {
        let old = now - self.days * 86400;
        let mut extra = self.entries.iter().filter(|e| !e.pinned).count().saturating_sub(self.max);
        let mut gone = vec![];
        for e in self.entries.iter().filter(|e| !e.pinned) {
            if extra > 0 || (self.days > 0 && e.time < old) {
                extra = extra.saturating_sub(1);
                gone.push(e.id);
            }
        }
        for id in gone {
            self.delete(id);
        }
    }

    fn write(&mut self, op: &[u8]) {
        self.apply(op);
        let rec = self.vault.seal(op);
        let mut buf = (rec.len() as u32).to_le_bytes().to_vec();
        buf.extend(rec);
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(self.log()) {
            let _ = f.write_all(&buf);
        }
    }
    fn compact(&mut self) {
        let mut buf = vec![];
        for e in &self.entries {
            let rec = self.vault.seal(&encode(e));
            buf.extend((rec.len() as u32).to_le_bytes());
            buf.extend(rec);
        }
        let _ = crate::config::write_atomic(&self.log(), &buf);
    }
    fn sweep_blobs(&self) {
        for f in fs::read_dir(self.dir.join("blobs")).into_iter().flatten().flatten() {
            let id = u64::from_str_radix(&f.file_name().to_string_lossy(), 16).unwrap_or(0);
            if self.get(id).is_none_or(|e| !e.blob) {
                let _ = fs::remove_file(f.path());
            }
        }
    }
    fn apply(&mut self, op: &[u8]) -> Option<()> {
        let mut r = Rd(op);
        match r.u8()? {
            1 => {
                let e = Entry {
                    id: r.u64()?, time: r.u64()? as i64,
                    kind: match r.u8()? { 0 => Kind::Text, 1 => Kind::Image { w: r.u32()?, h: r.u32()? }, _ => Kind::Files },
                    text: r.str()?, source: r.str()?, size: r.u64()?, hash: r.u64()?,
                    blob: r.u8()? == 1, pinned: r.u8()? == 1,
                };
                self.next = self.next.max(e.id + 1);
                self.entries.push(e);
            }
            2 => {
                let (id, t) = (r.u64()?, r.u64()? as i64);
                let i = self.entries.iter().position(|e| e.id == id)?;
                let mut e = self.entries.remove(i);
                e.time = t;
                self.entries.push(e);
            }
            3 => {
                let id = r.u64()?;
                self.entries.retain(|e| e.id != id);
            }
            4 => {
                let (id, on) = (r.u64()?, r.u64()? == 1);
                self.entries.iter_mut().find(|e| e.id == id)?.pinned = on;
            }
            _ => return None,
        }
        Some(())
    }
}

fn op_u64s(op: u8, v: &[u64]) -> Vec<u8> {
    let mut b = vec![op];
    v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    b
}
fn encode(e: &Entry) -> Vec<u8> {
    let mut b = op_u64s(1, &[e.id, e.time as u64]);
    match e.kind {
        Kind::Text => b.push(0),
        Kind::Image { w, h } => {
            b.push(1);
            b.extend(w.to_le_bytes());
            b.extend(h.to_le_bytes());
        }
        Kind::Files => b.push(2),
    }
    for s in [&e.text, &e.source] {
        b.extend((s.len() as u32).to_le_bytes());
        b.extend(s.as_bytes());
    }
    b.extend(e.size.to_le_bytes());
    b.extend(e.hash.to_le_bytes());
    b.extend([e.blob as u8, e.pinned as u8]);
    b
}
struct Rd<'a>(&'a [u8]);
impl Rd<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    fn u64(&mut self) -> Option<u64> { Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?)) }
    fn str(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(1);
    fn rng(b: &mut [u8]) {
        for c in b.chunks_mut(8) {
            let v = N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E3779B97F4A7C15).to_le_bytes();
            c.copy_from_slice(&v[..c.len()]);
        }
    }
    fn tmp() -> PathBuf {
        std::env::temp_dir().join(format!("vut-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
    }
    fn open(d: &PathBuf, max: usize, now: i64) -> Store {
        Store::open(d.clone(), Vault::new(&[7; 32], rng), max, 30, now)
    }
    fn text<'a>(t: &'a str) -> New<'a> {
        New { kind: Kind::Text, text: t, source: "code.exe", blob: None, hash: fnv(t.as_bytes()), size: t.len() as u64 }
    }
    #[test]
    fn roundtrip_dedupe_pin_prune() {
        let d = tmp();
        let mut s = open(&d, 3, 1000);
        let a = s.add(text("mật khẩu bí mật"), 1000);
        s.add(text("b"), 1001);
        assert_eq!(s.add(text("mật khẩu bí mật"), 1002), a);
        assert_eq!(s.entries.last().unwrap().id, a);
        s.pin(a, true);
        for i in 0..5 {
            s.add(text(&format!("x{i}")), 1003 + i);
        }
        assert_eq!(s.entries.len(), 4);
        let before = s.entries.clone();
        drop(s);
        // trên đĩa không có plaintext
        let raw = fs::read(d.join("history.log")).unwrap();
        assert!(!raw.windows(8).any(|w| w == "bí mật".as_bytes()[..8].as_ref()));
        assert_eq!(open(&d, 3, 1010).entries, before);
        // quá hạn thì chỉ còn mục ghim
        let s = open(&d, 3, 1010 + 31 * 86400);
        assert_eq!(s.entries.iter().map(|e| e.id).collect::<Vec<_>>(), [a]);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn long_text_and_blobs() {
        let d = tmp();
        let mut s = open(&d, 10, 0);
        let long = "ă".repeat(20_000);
        let id = s.add(text(&long), 1);
        let e = s.get(id).unwrap().clone();
        assert!(e.blob && e.text.len() <= INLINE_TEXT);
        assert_eq!(s.full_text(&e), long);
        s.delete(id);
        assert!(s.blobs().read(id).is_none());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn torn_tail_and_wrong_key() {
        let d = tmp();
        let mut s = open(&d, 10, 0);
        s.add(text("một"), 1);
        s.add(text("hai"), 2);
        let mut raw = fs::read(d.join("history.log")).unwrap();
        raw.truncate(raw.len() - 5);
        fs::write(d.join("history.log"), &raw).unwrap();
        let mut s = open(&d, 10, 3);
        assert_eq!(s.entries.len(), 1);
        s.add(text("ba"), 4);
        assert_eq!(open(&d, 10, 5).entries.len(), 2);
        assert_eq!(Store::open(d.clone(), Vault::new(&[8; 32], rng), 10, 30, 5).entries.len(), 0);
        fs::remove_dir_all(d).unwrap();
    }
}
