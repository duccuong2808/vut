//! Tìm toàn máy nhờ chỉ mục có sẵn của phần mềm khác: Arke, goz hoặc Everything.
//! Phần này lo việc chọn, xếp hạng và trạng thái hỏi; `win/engine.rs` lo đường truyền.
use crate::{config::Config, files::{self, Entry}, search::{fold, score}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Arke, Goz, Everything }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Missing, Stopped, Running }

impl Engine {
    pub const ALL: [Engine; 3] = [Engine::Arke, Engine::Goz, Engine::Everything];
    /// Giá trị của `engine=` trong config.ini.
    pub fn key(self) -> &'static str {
        match self { Engine::Arke => "arke", Engine::Goz => "goz", Engine::Everything => "everything" }
    }
    pub fn name(self) -> &'static str {
        match self { Engine::Arke => "Arke", Engine::Goz => "goz", Engine::Everything => "Everything" }
    }
    /// None = không tìm toàn máy.
    pub fn chosen(c: &Config) -> Option<Engine> {
        match c.get("engine", "") {
            // Trước khi có nhiều lựa chọn chỉ có công tắc arke=0/1
            "" => c.flag("arke", true).then_some(Engine::Arke),
            k => Engine::ALL.into_iter().find(|e| e.key() == k),
        }
    }
    /// Một mục trong danh sách ứng dụng đã cài của Windows có phải là phần mềm này không.
    pub fn is_app(self, name: &str, publisher: &str) -> bool {
        match self {
            Engine::Everything => name.starts_with("Everything") && publisher.to_lowercase().contains("voidtools"),
            _ => name.eq_ignore_ascii_case(self.name()),
        }
    }
}

/// Thư mục hệ thống và thư mục sinh tự động: gần như không ai tìm file trong đó. Viết thường.
const JUNK: [&str; 12] = [
    "\\windows\\winsxs\\", "\\windows\\softwaredistribution\\", "\\windows\\servicing\\", "\\windows\\installer\\", "\\$recycle.bin\\",
    "\\appdata\\local\\temp\\", "\\node_modules\\", "\\__pycache__\\", "\\.git\\", "\\.cargo\\registry\\", "\\target\\debug\\", "\\target\\release\\",
];
/// Đôi khi vẫn cần (`notepad.exe`, file cấu hình) nhưng xếp sau file của người dùng.
const BACKSTAGE: [&str; 5] = [":\\windows\\", ":\\program files", ":\\programdata\\", "\\appdata\\", "\\."];

/// FILETIME sang giây Unix; 0 nếu không có ngày.
pub fn unix(filetime: u64) -> i64 {
    // Everything dùng số lớn nhất cho "không rõ"
    if filetime > i64::MAX as u64 { 0 } else { (filetime as i64 / 10_000_000 - 11_644_473_600).max(0) }
}

/// Từ khoá gửi cho goz và Everything: thêm phần loại trừ, để file hệ thống không chiếm hết số kết quả được lấy.
pub fn query(q: &str) -> String {
    if q.trim().chars().count() < 3 || q.contains(['|', '<', '>', '"', '\\']) {
        return q.into();
    }
    JUNK.iter().fold(q.to_string(), |s, d| s + &format!(" !path:\"{d}\""))
}

/// goz và Everything không chấm điểm: bỏ file rác, xếp theo độ khớp tên như nhóm Tệp, giữ `max` mục.
/// `v` đang theo thứ tự của phần mềm đó; mục ngang điểm giữ nguyên thứ tự.
pub fn rank(q: &str, v: Vec<Entry>, max: usize, now: i64) -> Vec<Entry> {
    let typed_path = q.contains('\\');
    let words: Vec<&str> = q.split_whitespace().filter(|w| !w.contains([':', '|', '<', '>', '"', '!', '*', '?', '\\', '/'])).collect();
    let words = fold(&words.join(" "));
    let mut r: Vec<(i32, Entry)> = v.into_iter().filter_map(|e| {
        let p = e.path_str().to_lowercase() + if e.dir { "\\" } else { "" };
        if !typed_path && JUNK.iter().any(|d| p.contains(d)) {
            return None;
        }
        let mut s = match score(&words, e.folded()) {
            _ if words.is_empty() => return Some((0, e)),
            Some(s) => s,
            None => -1000,
        };
        s += files::freshness(now - e.mtime);
        if e.dir { s -= 5; }
        if BACKSTAGE.iter().any(|d| p.contains(d)) { s -= 250; }
        Some((s, e))
    }).collect();
    r.sort_by_key(|(s, _)| -s);
    r.truncate(max);
    r.into_iter().map(|(_, e)| e).collect()
}

/// Kết quả gần nhất nhận được, và lượt hỏi đang chờ.
#[derive(Default)]
pub struct Remote {
    /// Đã hỏi ai, từ khoá nào để có `hits`; None = chưa hỏi.
    asked: Option<(Engine, String)>,
    busy: Option<Engine>,
    pub hits: Vec<Entry>,
}
impl Remote {
    /// Có cần gửi câu hỏi cho `q` bây giờ không. Mỗi lúc chỉ một lượt: gõ nhanh hay bên kia treo
    /// cũng không dồn lại nhiều thread; lượt về xong thì gọi lại hàm này để hỏi chữ mới nhất.
    /// Đổi sang phần mềm khác thì không phải chờ lượt cũ.
    pub fn need(&mut self, e: Engine, q: &str) -> bool {
        if q.trim().is_empty() {
            self.clear();
            return false;
        }
        let ask = self.busy != Some(e) && !self.fresh(e, q);
        if ask { self.busy = Some(e); }
        ask
    }
    pub fn done(&mut self, e: Engine, q: String, hits: Vec<Entry>) {
        // Đã đổi sang bên khác trong lúc chờ: câu trả lời này không còn cần
        if self.busy == Some(e) {
            *self = Remote { asked: Some((e, q)), busy: None, hits };
        }
    }
    pub fn clear(&mut self) {
        self.asked = None;
        self.hits = vec![];
    }
    /// `hits` có đúng là của từ khoá này không.
    pub fn fresh(&self, e: Engine, q: &str) -> bool {
        self.of(e) && self.asked.as_ref().is_some_and(|a| a.1 == q)
    }
    /// `hits` có phải do phần mềm này trả về không.
    pub fn of(&self, e: Engine) -> bool {
        self.asked.as_ref().is_some_and(|a| a.0 == e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Engine::*;

    fn e(p: &str) -> Entry {
        Entry::new(p.into(), false, 0, 0).unwrap()
    }
    fn names(v: &[Entry]) -> Vec<&str> {
        v.iter().map(|e| e.name()).collect()
    }

    #[test]
    fn config_picks_the_engine_and_honours_the_old_switch() {
        let p = std::env::temp_dir().join(format!("vut-engine-{}.ini", std::process::id()));
        for (ini, want) in [("", Some(Arke)), ("arke=0", None), ("arke=1", Some(Arke)), ("arke=0\nengine=goz", Some(Goz)), ("engine=everything", Some(Everything)), ("engine=off", None), ("engine=???", None)] {
            std::fs::write(&p, ini).unwrap();
            assert_eq!(Engine::chosen(&Config::load(p.clone())), want, "{ini}");
        }
        let _ = std::fs::remove_file(&p);
    }
    #[test]
    fn installed_apps_are_recognised_by_name_and_publisher() {
        assert!(Arke.is_app("Arke", "Arke contributors"));
        assert!(Everything.is_app("Everything 1.4.1.1032 (x64)", "voidtools"));
        assert!(Everything.is_app("Everything 1.5.0.1400b (x64)", "voidtools"));
        assert!(!Everything.is_app("Everything Bagel", "Bakery"));
        assert!(!Arke.is_app("Arkestra", "X"));
        assert!(!Goz.is_app("Everything 1.4", "voidtools"));
    }
    #[test]
    fn unix_time() {
        assert_eq!(unix((1_707_541_200 + 11_644_473_600) * 10_000_000), 1_707_541_200);
        assert_eq!((unix(0), unix(u64::MAX)), (0, 0));
    }

    #[test]
    fn query_leaves_out_system_folders_unless_the_words_could_change_meaning() {
        assert!(query("report").starts_with("report !path:\"\\windows\\winsxs\\\" "), "{}", query("report"));
        assert!(query("report ext:pdf").contains("winsxs"));
        // `a | b !c` là `a | (b !c)`; ngoặc hay nháy có thể còn chưa gõ hết
        for q in ["a|b", "<a b", "\"a b", "c:\\windows\\win"] {
            assert_eq!(query(q), q);
        }
        // Một, hai chữ khớp hàng trăm nghìn file: loại trừ ở bên kia mất tới 300 ms, để Vụt tự lọc
        assert_eq!((query("re").as_str(), query(" a ").as_str()), ("re", " a "));
    }
    #[test]
    fn rank_drops_junk_and_puts_the_best_name_first() {
        let v = vec![
            e("C:\\Windows\\WinSxS\\x\\report.txt"), e("D:\\app\\node_modules\\report\\report.js"), e("D:\\app\\TARGET\\release\\report.d"),
            e("C:\\Users\\a\\AppData\\Local\\x\\report.txt"), e("D:\\work\\my old report.txt"), e("D:\\work\\report.txt"),
            Entry::new("D:\\report\\node_modules".into(), true, 0, 0).unwrap(), Entry::new("D:\\report\\target\\release".into(), true, 0, 0).unwrap(),
        ];
        let r = rank("report", v, 50, 0);
        assert_eq!(r.iter().map(|e| e.path_str()).collect::<Vec<_>>(), ["D:\\work\\report.txt", "D:\\work\\my old report.txt", "C:\\Users\\a\\AppData\\Local\\x\\report.txt"]);
    }
    /// Gõ hẳn đường dẫn là cố ý tìm trong đó.
    #[test]
    fn rank_keeps_system_files_when_a_path_is_typed() {
        assert_eq!(rank("c:\\windows\\winsxs\\ report", vec![e("C:\\Windows\\WinSxS\\x\\report.txt")], 50, 0).len(), 1);
    }
    /// Bộ lọc như `ext:pdf` không nằm trong tên: chỉ chấm điểm phần chữ, còn lại tin phần mềm đó.
    #[test]
    fn rank_ignores_filters_when_scoring() {
        let v = || vec![e("D:\\b.pdf"), e("D:\\a report.pdf"), e("D:\\report.pdf")];
        assert_eq!(names(&rank("ext:pdf", v(), 50, 0)), ["b.pdf", "a report.pdf", "report.pdf"]);
        assert_eq!(names(&rank("report ext:pdf", v(), 50, 0)), ["report.pdf", "a report.pdf", "b.pdf"]);
        assert_eq!(names(&rank("ext:pdf", v(), 2, 0)), ["b.pdf", "a report.pdf"]);
    }

    #[test]
    fn asks_once_per_query_and_one_at_a_time() {
        let mut r = Remote::default();
        assert!(!r.need(Arke, "  "));
        assert!(r.need(Arke, "re"));
        assert!(!r.need(Arke, "re"), "đang chờ");
        assert!(!r.need(Arke, "rep"), "mỗi lúc chỉ một lượt");
        r.done(Arke, "re".into(), vec![e("C:\\report.txt")]);
        assert!(!r.fresh(Arke, "rep"));
        assert!(r.need(Arke, "rep"), "chữ đã đổi trong lúc chờ");
        r.done(Arke, "rep".into(), vec![]);
        assert!(r.fresh(Arke, "rep"));
        assert!(!r.need(Arke, "rep"), "không có kết quả cũng không hỏi lại mãi");
    }
    #[test]
    fn clear_forgets_hits_but_not_a_pending_request() {
        let mut r = Remote::default();
        assert!(r.need(Goz, "a"));
        r.clear();
        assert!(!r.need(Goz, "b"), "lượt cũ chưa về");
        r.done(Goz, "a".into(), vec![e("C:\\a.txt")]);
        r.clear();
        assert!(r.hits.is_empty());
        assert!(r.need(Goz, "a"), "mở lại cửa sổ thì hỏi lại");
    }
    #[test]
    fn empty_query_drops_old_hits() {
        let mut r = Remote::default();
        r.need(Arke, "a");
        r.done(Arke, "a".into(), vec![e("C:\\a.txt")]);
        assert_eq!(r.hits.len(), 1);
        assert!(!r.need(Arke, ""));
        assert!(r.hits.is_empty());
    }
    /// Đổi phần mềm lúc bên cũ đang treo: hỏi bên mới ngay, và câu trả lời muộn của bên cũ không chen vào.
    #[test]
    fn switching_engine_does_not_wait_for_the_old_one() {
        let mut r = Remote::default();
        assert!(r.need(Arke, "a"));
        assert!(r.need(Goz, "a"));
        r.done(Goz, "a".into(), vec![e("C:\\goz.txt")]);
        r.done(Arke, "a".into(), vec![e("C:\\arke.txt")]);
        assert_eq!(names(&r.hits), ["goz.txt"]);
        assert!(r.of(Goz) && !r.of(Arke));
        assert!(!r.need(Goz, "a"));
        assert!(r.need(Arke, "a"));
    }
}
