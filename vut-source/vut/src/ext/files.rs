//! Tìm file theo tên trong Desktop, Documents, Downloads, Pictures, Videos, Music
//! và các thư mục thêm bằng `file_dirs=` trong config.ini (cách nhau bởi dấu ;).
use super::*;
use crate::win::{self, shell};
use vut_core::{engine::Engine, files::{self, Entry}};
use std::path::Path;
use windows::Win32::UI::Shell::*;

pub struct Files(pub Sh);

/// Phần mềm dùng để tìm toàn máy; None = tắt.
pub fn engine(sh: &Shared) -> Option<Engine> {
    Engine::chosen(&sh.config.borrow())
}
/// Tên nhóm kết quả toàn máy.
fn whole(e: Engine) -> &'static str {
    match e {
        Engine::Arke => tr("Whole PC (Arke)"),
        Engine::Goz => tr("Whole PC (goz)"),
        Engine::Everything => tr("Whole PC (Everything)"),
    }
}

/// Thư mục được quét.
pub fn roots(sh: &Shared) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Videos, &FOLDERID_Music]
        .into_iter().filter_map(shell::folder).collect();
    for d in sh.config.borrow().get("file_dirs", "").split(';').map(str::trim).filter(|d| !d.is_empty()) {
        v.push(PathBuf::from(d));
    }
    v.retain(|d| d.is_dir());
    v
}

/// Chạy ở thread phụ (đã gọi `shell::com`).
pub fn build(roots: Vec<PathBuf>) -> Vec<Entry> {
    let mut v = files::scan(&roots, &files::DEFAULT);
    let mut recent: Vec<(i64, PathBuf)> = shell::folder(&FOLDERID_Recent).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
        .map(|f| (f.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64), f.path())).collect();
    recent.sort_by_key(|r| -r.0);
    let targets: Vec<PathBuf> = recent.into_iter().take(150).filter_map(|(_, l)| shell::lnk_target(&l)).map(PathBuf::from).collect();
    files::mark_recent(&mut v, &targets);
    v
}

fn parent(p: &Path) -> String {
    let s = p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    match std::env::var("USERPROFILE") {
        Ok(h) if !h.is_empty() && s.to_lowercase().starts_with(&h.to_lowercase()) => format!("~{}", &s[h.len()..]),
        _ => s,
    }
}

fn item(e: &Entry, score: i32, section: &'static str) -> Item {
    let p = e.path_str().to_string();
    let dir = e.dir;
    let tag = if dir { tr("Folder").to_string() } else { win::time_label(e.mtime) };
    Item::new(format!("file:{p}"), Icon::Shell(p.clone()), e.name(), move || actions(&p, dir))
        .sub(parent(e.path())).tag(tag).section(section).score(score)
}

fn actions(p: &str, dir: bool) -> Vec<Action> {
    let (a, b, c, d, e) = (p.to_string(), p.to_string(), p.to_string(), p.to_string(), p.to_string());
    let mut v = vec![act(if dir { tr("Open folder") } else { tr("Open") }, move |cx| {
        if shell::open(&a) { cx.hide(); } else { cx.toast(tr("Couldn't open this file")); }
    })];
    v.push(act(tr("Show in Explorer"), move |cx| { shell::reveal(&b); cx.hide(); }));
    v.push(act(tr("Copy path"), move |cx| { cx.copy(c.clone()).toast(tr("Copied")); }).key(ctrl_shift('C')));
    v.push(act(tr("Paste as path"), move |cx| { cx.op(Op::Paste(Clip::Text(d.clone()))); }).key(ctrl_shift('V')));
    if !dir {
        v.push(act(tr("Copy file"), move |cx| { cx.op(Op::Copy(Clip::Files(vec![e.clone()]))).toast(tr("Copied")); }).key(ctrl('C')));
    }
    v
}

const TEXT: &[&str] = &["txt", "md", "log", "csv", "tsv", "json", "xml", "yaml", "yml", "toml", "ini", "cfg", "conf", "html", "htm", "css", "js", "ts", "tsx", "jsx", "rs", "py", "c", "h", "cpp", "hpp", "cs", "java", "kt", "go", "rb", "php", "sql", "sh", "bat", "cmd", "ps1", "lua", "swift", "dart", "vue", "svelte"];

impl Extension for Files {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let t = q.folded.trim();
        if t.chars().count() < 3 || t.starts_with(':') || !self.0.config.borrow().flag("file_root", true) {
            return vec![];
        }
        let v = self.0.files.borrow();
        files::search(&v, t, 4, win::now()).into_iter().filter(|(s, _)| *s >= 600).map(|(s, i)| item(&v[i], s - 150, tr("Files"))).collect()
    }
    fn find(&mut self, key: &str) -> Option<Item> {
        let p = key.strip_prefix("file:")?;
        if let Some(e) = self.0.files.borrow().iter().find(|e| e.path_str() == p) {
            return Some(item(e, 0, tr("Files")));
        }
        // Chỉ mục chưa quét xong, hoặc file nằm ngoài các thư mục được quét
        let m = std::fs::metadata(p).ok()?;
        let e = Entry::new(p.into(), m.is_dir(), m.len(), vut_core::notes::mtime(Path::new(p)) / 1000)?;
        Some(item(&e, 0, tr("Files")))
    }
    fn tab(&self) -> Option<Tab> { Some(Tab::Files) }
    fn placeholder(&self) -> &'static str { tr("Search files by name") }
    fn split(&self) -> bool { true }
    fn empty(&self) -> (&'static str, &'static str) {
        if self.0.files.borrow().is_empty() { (tr("Indexing files…"), tr("This takes a few seconds the first time")) } else { (tr("No files found"), tr("Add folders with file_dirs= in config.ini")) }
    }
    fn list(&mut self, q: &Query) -> Vec<Item> {
        let v = self.0.files.borrow();
        if q.empty() {
            return files::latest(&v, 60).into_iter().map(|i| item(&v[i], 0, if v[i].recent { tr("Recently opened") } else { tr("Recently changed") })).collect();
        }
        let mut r: Vec<Item> = files::search(&v, &q.folded, 80, win::now()).into_iter().map(|(s, i)| item(&v[i], s, tr("Results"))).collect();
        if let Some(on) = engine(&self.0) {
            let all = self.0.whole.borrow();
            // Đang chờ câu trả lời cho chữ vừa gõ: giữ kết quả cũ còn khớp để danh sách không nháy
            let fresh = all.fresh(on, q.raw);
            let hits = if all.of(on) { &all.hits[..] } else { &[] };
            let seen: std::collections::HashSet<String> = r.iter().map(|i| i.key.to_lowercase()).collect();
            r.extend(hits.iter().filter(|e| fresh || q.score(e.name()).is_some()).map(|e| item(e, 0, whole(on))).filter(|i| !seen.contains(&i.key.to_lowercase())));
        }
        r
    }
    fn on_hide(&mut self) {
        self.0.whole.borrow_mut().clear();
    }
    fn detail(&mut self, key: &str) -> Option<Detail> {
        let p = PathBuf::from(key.strip_prefix("file:")?);
        let m = std::fs::metadata(&p).ok()?;
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let preview = if m.is_file() && m.len() < 4 << 20 && TEXT.contains(&ext.as_str()) {
            let mut b = vec![0u8; 4096];
            let n = std::io::Read::read(&mut std::fs::File::open(&p).ok()?, &mut b).unwrap_or(0);
            b.truncate(n);
            Preview::Code(String::from_utf8_lossy(&b).replace('\r', "").replace('\t', "    "))
        } else {
            Preview::Text(String::new())
        };
        let mut meta = vec![(tr("Folder"), parent(&p))];
        if m.is_file() {
            meta.push((tr("Size"), size_label(m.len())));
        }
        meta.push((tr("Modified"), win::time_label(vut_core::notes::mtime(&p) / 1000)));
        if !ext.is_empty() {
            meta.push((tr("Type"), ext.to_uppercase()));
        }
        Some(Detail { preview, meta })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(p: &str) -> Entry {
        Entry::new(p.into(), false, 1, 0).unwrap()
    }
    fn answer(sh: &Sh, e: Engine, q: &str, paths: &[&str]) {
        let mut r = sh.whole.borrow_mut();
        assert!(r.need(e, q));
        r.done(e, q.into(), paths.iter().map(|p| entry(p)).collect());
    }
    fn titles(v: &[Item], section: &str) -> Vec<String> {
        v.iter().filter(|i| i.section == section).map(|i| i.title.clone()).collect()
    }
    #[test]
    fn whole_pc_group_follows_own_results_without_repeats() {
        let sh = super::super::tests::shared("file-whole");
        *sh.files.borrow_mut() = vec![entry("C:\\Docs\\report.txt")];
        for e in Engine::ALL {
            sh.config.borrow_mut().set("engine", e.key());
            answer(&sh, e, "report", &["c:\\docs\\REPORT.txt", "D:\\old\\report 2.txt"]);
            let v = Files(sh.clone()).list(&Query::new("report"));
            assert_eq!(v.iter().map(|i| i.section).collect::<Vec<_>>(), [tr("Results"), whole(e)]);
            assert!(whole(e).contains(e.name()));
            assert_eq!(titles(&v, whole(e)), ["report 2.txt"]);
            // Chưa gõ gì: chỉ có file gần đây
            assert!(titles(&Files(sh.clone()).list(&Query::new("")), whole(e)).is_empty());
        }
        sh.config.borrow_mut().set("engine", "off");
        assert_eq!(Files(sh.clone()).list(&Query::new("report")).len(), 1);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    /// Vừa đổi phần mềm: kết quả của phần mềm cũ không được hiện dưới tên phần mềm mới.
    #[test]
    fn hits_from_another_engine_are_not_shown() {
        let sh = super::super::tests::shared("file-switch");
        answer(&sh, Engine::Arke, "report", &["D:\\report.txt"]);
        assert_eq!(Files(sh.clone()).list(&Query::new("report")).len(), 1);
        sh.config.borrow_mut().set("engine", "goz");
        assert!(Files(sh.clone()).list(&Query::new("report")).is_empty());
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    /// Trong vài ms chờ câu trả lời mới, giữ lại kết quả cũ còn khớp để danh sách không nháy.
    #[test]
    fn whole_pc_group_keeps_only_matching_hits_while_waiting() {
        let sh = super::super::tests::shared("file-whole-wait");
        answer(&sh, Engine::Arke, "re", &["D:\\readme.md", "D:\\report.txt"]);
        let v = Files(sh.clone()).list(&Query::new("rep"));
        assert_eq!(titles(&v, tr("Whole PC (Arke)")), ["report.txt"]);
        // Đúng từ khoá thì tin phần mềm đó, kể cả bộ lọc riêng của nó
        answer(&sh, Engine::Arke, "ext:md", &["D:\\readme.md"]);
        assert_eq!(Files(sh.clone()).list(&Query::new("ext:md")).len(), 1);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn preview_shows_the_real_modified_time() {
        let sh = super::super::tests::shared("file-detail");
        let p = sh.data.join("a.txt");
        std::fs::write(&p, "x").unwrap();
        // 2024-02-10 05:00 UTC: cùng ngày ở mọi múi giờ từ UTC-5 tới UTC+14
        let t = 1_707_541_200;
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t)).unwrap();
        let d = Files(sh.clone()).detail(&format!("file:{}", p.display())).unwrap();
        let shown = &d.meta.iter().find(|m| m.0 == tr("Modified")).unwrap().1;
        assert_eq!(shown, "Feb 10, 2024");
        let _ = std::fs::remove_dir_all(&sh.data);
    }
}
