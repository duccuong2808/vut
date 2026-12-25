//! Lệnh hệ thống. Ví dụ ngắn nhất về một extension.
use super::*;
use crate::win::shell;
use windows::Win32::{System::{Power::SetSuspendState, Shutdown::LockWorkStation}, UI::Shell::SHEmptyRecycleBinW};

pub struct System(pub Sh);

impl Extension for System {
    fn root(&mut self, q: &Query) -> Vec<Item> {
        let paused = self.0.config.borrow().flag("clip_paused", false);
        let cmds: [(&str, &str, &str, Glyph, fn(&mut Cx)); 6] = [
            ("lock", mark("Lock PC"), "lock screen", Glyph::Lock, |c| {
                c.hide();
                unsafe { let _ = LockWorkStation(); }
            }),
            ("sleep", mark("Sleep"), "sleep suspend", Glyph::Moon, |c| {
                c.hide();
                unsafe { let _ = SetSuspendState(false, false, false); }
            }),
            ("restart", mark("Restart"), "restart reboot", Glyph::Restart, |c| confirm(c, mark("Restart this PC?"), mark("Restart"), "/r /t 0")),
            ("shutdown", mark("Shut down"), "shutdown power off", Glyph::Power, |c| confirm(c, mark("Shut down this PC now?"), mark("Shut down"), "/s /t 0")),
            ("trash", mark("Empty Recycle Bin"), "empty recycle bin trash", Glyph::Trash, |c| {
                c.hide();
                unsafe { let _ = SHEmptyRecycleBinW(None, None, 0); } // Windows tự hỏi xác nhận
            }),
            ("quit", mark("Quit Vụt"), "quit exit", Glyph::Power, |c| { c.op(Op::Quit); }),
        ];
        let sh = self.0.clone();
        let mut out: Vec<Item> = cmds
            .into_iter()
            .filter_map(|(id, name, alias, g, f)| {
                let s = q.both(name).or_else(|| q.score(alias).map(|s| s - 50))?;
                Some(Item::new(format!("sys:{id}"), Icon::Glyph(g, Hue::Da), tr(name), move || vec![act(tr("Run"), f)]).tag(tr("System")).section(tr("Commands")).score(s))
            })
            .collect();
        let name = if paused { mark("Resume clipboard recording") } else { mark("Pause clipboard recording") };
        if let Some(s) = q.both(name).filter(|_| self.0.on(CLIP) && (!q.empty() || paused)) {
            out.push(Item::new("sys:pause", Icon::Glyph(Glyph::Pause, Hue::San), tr(name), move || {
                let sh = sh.clone();
                vec![act(tr("Run"), move |c| {
                    sh.config.borrow_mut().set("clip_paused", if paused { "0" } else { "1" });
                    c.toast(if paused { tr("Recording clipboard") } else { tr("Clipboard recording paused") }).refresh();
                })]
            }).tag("Clipboard").section(tr("Commands")).score(s));
        }
        out
    }
}

fn confirm(c: &mut Cx, title: &'static str, label: &'static str, args: &'static str) {
    c.op(Op::Confirm(tr(title).into(), tr(label).into(), Rc::new(move |c| {
        c.hide();
        shell::run_hidden("shutdown.exe", args);
    })));
}
