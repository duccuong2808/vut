//! Gỡ ứng dụng: danh sách lấy từ registry và gói Store, mỗi mục có sẵn lệnh gỡ của chính nó.
//! Luôn hỏi lại, rồi để trình gỡ gốc làm việc; không quét file còn sót.
use super::*;
use crate::win::{packages, shell};
use vut_core::uninstall::{Entry, How};

pub struct Uninstall(pub Sh);

impl Extension for Uninstall {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        if q.empty() {
            return vec![];
        }
        let s = q.both("Uninstall apps").or_else(|| q.score("remove delete programs go cai dat xoa ung dung").map(|s| s - 50));
        s.map(|s| {
            Item::new("cmd:uninstall", Icon::Glyph(Glyph::Trash, Hue::San), tr("Uninstall apps"), || vec![act(tr("Open"), |c| { c.op(Op::Tab(Tab::Uninstall)).op(Op::Query(String::new())); })])
                .sub(tr("Choose an installed app and run its uninstaller")).tag(tr("System")).section(tr("Commands")).score(s)
        }).into_iter().collect()
    }
    fn tab(&self) -> Option<Tab> { Some(Tab::Uninstall) }
    fn placeholder(&self) -> &'static str { tr("Find an app to uninstall") }
    fn split(&self) -> bool { true }
    fn empty(&self) -> (&'static str, &'static str) {
        if self.0.installed.borrow().is_none() { (tr("Reading installed apps…"), "") } else { (tr("No apps to uninstall"), "") }
    }
    fn list(&mut self, q: &Query) -> Vec<Item> {
        let v = self.0.installed.borrow();
        let all = v.iter().flatten();
        if q.empty() {
            return all.map(|e| item(e, 0)).collect();
        }
        let hit = |s: &str| q.score(s).filter(|s| *s > 280);
        let mut out: Vec<Item> = all.filter_map(|e| Some(item(e, hit(&e.name).or_else(|| hit(&e.publisher).map(|s| s - 300))?))).collect();
        out.sort_by_key(|i| -i.score);
        out
    }
    fn detail(&mut self, key: &str) -> Option<Detail> {
        let v = self.0.installed.borrow();
        let e = v.iter().flatten().find(|e| e.key == key)?;
        let store = matches!(e.how, How::Store(_));
        let size = if e.size > 0 { size_label(e.size) } else { String::new() };
        let source = if store { "Microsoft Store" } else { tr("Desktop app") };
        let meta = [(tr("Version"), e.version.clone()), (tr("Publisher"), e.publisher.clone()), (tr("Size"), size), (tr("Folder"), e.location.clone()), (tr("Type"), source.into())]
            .into_iter().filter(|m| !m.1.is_empty()).collect();
        Some(Detail { preview: Preview::Text(e.name.clone()), meta })
    }
    fn on_hide(&mut self) {
        *self.0.installed.borrow_mut() = None;
    }
}

fn item(e: &Entry, score: i32) -> Item {
    let icon = e.icon.clone().map_or(Icon::Glyph(Glyph::App, Hue::Da), Icon::Shell);
    let e2 = e.clone();
    Item::new(e.key.clone(), icon, &e.name, move || actions(&e2)).section(tr("Installed apps")).score(score)
}

fn actions(e: &Entry) -> Vec<Action> {
    let (e1, name) = (e.clone(), e.name.clone());
    let mut v = vec![
        act(tr("Uninstall…"), move |c| {
            let e = e1.clone();
            let mut title = tf("Uninstall “{}”?", &[&e.label()]);
            if matches!(e.how, How::Store(_)) {
                title += "\n";
                title += tr("Its data on this PC is removed too.");
            }
            c.op(Op::Confirm(title, tr("Uninstall").into(), Rc::new(move |c| start(&e, c))));
        }).danger(),
        act(tr("Open Installed apps in Windows"), |c| {
            shell::open("ms-settings:appsfeatures");
            c.hide();
        }),
    ];
    if !e.location.is_empty() {
        let p = e.location.clone();
        v.push(act(tr("Show app location"), move |c| {
            if std::path::Path::new(&p).is_dir() && shell::open(&p) { c.hide(); } else { c.toast(tr("Couldn't open this folder")); }
        }).key(ctrl_shift('E')));
    }
    v.push(act(tr("Copy name"), move |c| { c.copy(name.clone()).toast(tr("Copied")); }).key(ctrl_shift('C')));
    v
}

/// Chỉ gọi sau khi người dùng đã xác nhận.
fn start(e: &Entry, c: &mut Cx) {
    match &e.how {
        How::Run { exe, args } => {
            if shell::run(exe, args) { c.op(Op::RescanApps).hide(); } else { c.toast(tr("Couldn't start the uninstaller")); }
        }
        How::Store(full) => {
            packages::remove(full.clone(), e.name.clone());
            c.toast(tf("Uninstalling {}…", &[&e.name]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vut_core::uninstall::{tidy, Raw};

    fn sample(name: &'static str) -> (Sh, Uninstall) {
        let sh = super::super::tests::shared(name);
        let raw = |id: &str, name: &str, publisher: &str| Entry::from_raw(Raw { hive: "user", id: id.into(), name: name.into(), version: "1.2".into(), publisher: publisher.into(), command: r"C:\khong-co\un.exe".into(), ..Default::default() }).unwrap();
        let store = Entry { key: "uninst:store:cal".into(), how: How::Store("khong-co".into()), ..raw("cal", "Máy tính", "Microsoft") };
        *sh.installed.borrow_mut() = Some(tidy(vec![raw("z", "Zed", "Zed Industries"), raw("v", "VLC media player", "VideoLAN"), store]));
        (sh.clone(), Uninstall(sh))
    }
    fn keys(u: &mut Uninstall, q: &str) -> Vec<String> {
        u.list(&Query::new(q)).into_iter().map(|i| i.key).collect()
    }

    #[test]
    fn lists_and_filters() {
        let (sh, mut u) = sample("uninst-list");
        assert_eq!(keys(&mut u, ""), ["uninst:store:cal", "uninst:user:v", "uninst:user:z"]);
        assert_eq!(keys(&mut u, "vlc"), ["uninst:user:v"]);
        assert_eq!(keys(&mut u, "may tinh"), ["uninst:store:cal"]);
        assert_eq!(keys(&mut u, "videolan"), ["uninst:user:v"]);
        let d = u.detail("uninst:user:z").unwrap();
        assert!(d.meta.iter().any(|m| m.1 == "1.2") && d.meta.iter().all(|m| !m.1.is_empty()));
        assert!(!u.list(&Query::new("")).iter().any(Item::aliasable));
        u.on_hide();
        assert!(sh.installed.borrow().is_none());
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn enter_only_asks() {
        let (sh, mut u) = sample("uninst-ask");
        for i in u.list(&Query::new("")) {
            let store = i.key.starts_with("uninst:store:");
            let mut c = Cx::default();
            ((i.actions)()[0].run)(&mut c);
            let [Op::Confirm(title, ..)] = &c.ops[..] else { panic!("{}: phải hỏi lại trước", i.key) };
            assert!(title.contains(&i.title) && title.contains("1.2"), "{title}");
            assert_eq!(title.contains('\n'), store, "{title}");
        }
        let _ = std::fs::remove_dir_all(&sh.data);
    }
    #[test]
    fn missing_uninstaller_is_reported() {
        let (sh, u) = sample("uninst-missing");
        let mut c = Cx::default();
        start(sh.installed.borrow().iter().flatten().find(|e| e.name == "Zed").unwrap(), &mut c);
        assert!(matches!(&c.ops[..], [Op::Toast(_)]));
        drop(u);
        let _ = std::fs::remove_dir_all(&sh.data);
    }
}
