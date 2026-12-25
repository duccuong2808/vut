//! Tìm và mở ứng dụng.
use super::*;
use crate::win::shell;

pub struct Apps(pub Sh);

impl Extension for Apps {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        self.0.apps.borrow().iter().filter_map(|a| Some(item(a).score(search::score(&q.folded, &a.folded)? + 20))).collect()
    }
    fn find(&mut self, key: &str) -> Option<Item> {
        let name = key.strip_prefix("app:")?;
        self.0.apps.borrow().iter().find(|a| a.folded == name).map(item)
    }
}

fn item(a: &App) -> Item {
    let a2 = a.clone();
    Item::new(a.key(), Icon::Shell(a.target()), &a.name, move || actions(&a2)).tag(tr("Application")).section(tr("Application"))
}

fn actions(a: &App) -> Vec<Action> {
    let t = a.target();
    let mut v = vec![act(tr("Open"), move |c| {
        if shell::open(&t) { c.hide(); } else { c.toast(tr("Couldn't open this app")); }
    })];
    if let Some(l) = &a.lnk {
        let p = l.to_string_lossy().into_owned();
        v.push(act(tr("Run as administrator"), move |c| {
            c.hide();
            shell::run_as_admin(&p);
        }));
        let l = l.clone();
        v.push(act(tr("Show app location"), move |c| {
            shell::reveal(&shell::lnk_target(&l).unwrap_or_else(|| l.to_string_lossy().into_owned()));
            c.hide();
        }).key(ctrl_shift('E')));
    }
    let n = a.name.clone();
    v.push(act(tr("Copy name"), move |c| { c.copy(n.clone()).toast(tr("Copied")); }).key(ctrl_shift('C')));
    v
}
