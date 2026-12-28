//! Explicit desktop integration run. No service effects in --verify.
use super::*;
use std::{fs::File, io::Write};

struct Probe {
    gallery: Gallery,
    step: u32,
    out: File,
    failed: bool,
}
pub fn start() {
    let mut args = std::env::args_os().skip(2);
    let out = File::create_new(args.next().expect("report path")).expect("new report");
    let mut gallery = Gallery::open("ui.clipboard");
    gallery.interactive = true;
    gallery.edit("clip", "Onbit 접근성 알림".into());
    run(Probe {
        gallery,
        step: 0,
        out,
        failed: false,
    })
}
impl Probe {
    fn log(&mut self, name: &str, ok: bool, detail: impl std::fmt::Debug) {
        self.failed |= !ok;
        writeln!(self.out, "{name} ok={ok} {detail:?}").unwrap();
        self.out.flush().unwrap();
    }
}
impl Application for Probe {
    fn title(&self) -> &str {
        "Onbit Gallery Dev"
    }
    fn size(&self) -> (i32, i32) {
        self.gallery.size()
    }
    fn render(&self) -> Ui {
        self.gallery.render()
    }
    fn value(&self, key: &str) -> &str {
        self.gallery.value(key)
    }
    fn edit(&mut self, key: &str, value: String) {
        self.gallery.edit(key, value)
    }
    fn animating(&self) -> bool {
        true
    }
    fn dispatch(&mut self, event: &Action) {
        self.gallery.dispatch(event)
    }
    fn tick(&mut self) {
        self.step += 1;
        match self.step {
            12 => {
                let result = services::check_clipboard();
                self.log("clipboard", result.is_ok(), result);
            }
            25 => {
                let result = services::announce("Onbit 접근성 알림");
                self.log("announcement_request", result.is_ok(), result);
            }
            75 => {
                self.log("finished", !self.failed, ());
                std::process::exit(i32::from(self.failed))
            }
            _ => {}
        }
    }
}
