//! Keep fixed decorations above the changing native controls. The opposite
//! controls are usable only while both the model and field values still match.
use super::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Shared {
    prior: Option<Ui>,
    pub(super) other: Option<Scene>,
    offered: bool,
    fields: Vec<(String, Id, bool)>,
    values: Vec<String>,
    until: Option<Instant>,
    pub(super) common: usize,
    pub(super) elapsed: Duration,
}

fn compatible(a: &Ui, b: &Ui) -> usize {
    if a.dark == b.dark
        || [a, b]
            .iter()
            .any(|ui| !ui.looks.is_empty() || !ui.shadows.is_empty())
        || !a.scrolls.is_empty()
        || !b.scrolls.is_empty()
        || a.items.iter().zip(&b.items).any(|(l, r)| {
            l.action != r.action
                || l.rect != r.rect
                || matches!(l.kind, Kind::Field(_)) != matches!(r.kind, Kind::Field(_))
        })
        || a.items.len() != b.items.len()
        || a.items.len() > 160
        || !a.items.iter().chain(&b.items).all(|it| {
            matches!(
                it.kind,
                Kind::Text(_) | Kind::Icon(..) | Kind::Box(..) | Kind::Btn(_) | Kind::Field(false)
            )
        })
    {
        return 0;
    }
    a.items
        .iter()
        .zip(&b.items)
        .rev()
        .take_while(|(x, y)| x == y && matches!(x.kind, Kind::Text(_) | Kind::Box(..)))
        .count()
}

impl Host {
    pub(super) unsafe fn offer_preview(&mut self) {
        if self
            .ui
            .items
            .iter()
            .any(|it| matches!(it.kind, Kind::Field(true) | Kind::TextArea))
            || self
                .fields
                .iter()
                .any(|(k, _, _)| !self.app.value(k).is_empty())
        {
            return;
        }
        self.shared.offered = true;
        self.shared.until = Some(Instant::now() + Duration::from_secs(2));
        self.shared_timer(0.08);
    }
    unsafe fn shared_timer(&self, delay: f64) {
        let _: () = msg_send![self.target,performSelector:sel!(themeIdle:),withObject:self.target,afterDelay:delay];
    }
    unsafe fn drop_shared(&mut self) {
        let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:self.target,selector:sel!(themeIdle:),object:self.target];
        if let Some(old) = self.shared.other.take() {
            let _: () = msg_send![old.root, removeFromSuperview];
            for &v in &self.views[self.views.len() - self.shared.common..] {
                let _: () = msg_send![self.root,addSubview:v];
            }
        }
        self.shared = Shared::default();
    }
    unsafe fn unfocused(&self) -> bool {
        let first: Id = msg_send![self.window, firstResponder];
        first.is_null() || first == self.window
    }
    pub(super) unsafe fn shared_transition(&mut self, ui: &Ui, allowed: bool) -> bool {
        let changed = self.ui.dark != ui.dark;
        if self.shared.until.is_some() {
            if allowed
                && changed
                && self.unfocused()
                && let Some(other) = &mut self.shared.other
                && other.ui.theme == ui.theme
                && other.ui.items == ui.items
                && self
                    .shared
                    .fields
                    .iter()
                    .zip(&self.shared.values)
                    .all(|((k, _, _), v)| self.app.value(k) == v)
            {
                // The two trees already have their final appearance. Submit
                // both visibility changes atomically without layer transitions.
                let transaction = class!(CATransaction);
                let _: () = msg_send![transaction, begin];
                let _: () = msg_send![transaction,setDisableActions:true];
                let _: () = msg_send![self.root,setHidden:true];
                std::mem::swap(&mut self.root, &mut other.root);
                std::mem::swap(&mut self.views, &mut other.views);
                std::mem::swap(&mut self.ui, &mut other.ui);
                self.ui.items.clone_from(&ui.items);
                self.ui.gestures.clone_from(&ui.gestures);
                self.ui.viewport = ui.viewport;
                self.ui.variant = ui.variant;
                std::mem::swap(&mut self.fields, &mut self.shared.fields);
                let _: () = msg_send![self.root,setHidden:false];
                let _: () = msg_send![transaction, commit];
                let title: *const NSString = msg_send![self.window, title];
                if (*title).to_string() != self.app.title() {
                    let _: () = msg_send![self.window,setTitle:&*ns(self.app.title())];
                }
                self.shared.until = Some(Instant::now() + Duration::from_secs(2));
                return true;
            }
            self.drop_shared();
        }
        if allowed && changed && !self.root.is_null() && self.unfocused() {
            let common = compatible(&self.ui, ui);
            if common >= 4 && common < ui.items.len() {
                self.shared.prior = Some(self.ui.clone());
                self.shared.common = common;
                self.shared.until = Some(Instant::now() + Duration::from_secs(2));
                self.shared_timer(0.08);
            }
        }
        false
    }
    pub(super) unsafe fn theme_idle(&mut self) {
        let Some(end) = self.shared.until else { return };
        let wait = end.saturating_duration_since(Instant::now());
        // Mounting a hidden sibling leaves the original editor attached.
        // Swapping while the user edits is always prohibited above.
        if wait.is_zero() || (!self.shared.offered && !self.unfocused()) {
            self.drop_shared();
            return;
        }
        let start = Instant::now();
        if self.shared.offered {
            self.shared.offered = false;
            let Some(prior) = self.app.alternate_preview() else {
                self.drop_shared();
                return;
            };
            let common = compatible(&self.ui, &prior);
            if common < 4 || common >= prior.items.len() {
                self.drop_shared();
                return;
            }
            self.shared.common = common;
            self.shared.prior = Some(prior);
        }
        self.shared_timer(wait.as_secs_f64());
        let Some(mut prior) = self.shared.prior.take() else {
            return;
        };
        let split = prior.items.len() - self.shared.common;
        let tail = prior.items.split_off(split);
        let active = Scene {
            root: std::mem::replace(&mut self.root, null_mut()),
            views: std::mem::take(&mut self.views),
            ui: std::mem::take(&mut self.ui),
            key: String::new(),
        };
        let fields = std::mem::take(&mut self.fields);
        self.mount(prior, false, false, true);
        self.ui.items.extend(tail);
        for &v in &active.views[split..] {
            let _: () = msg_send![self.container,addSubview:v];
            self.views.push(v);
        }
        self.shared.values = self
            .fields
            .iter()
            .map(|(k, _, _)| self.app.value(k).to_owned())
            .collect();
        self.shared.fields = std::mem::replace(&mut self.fields, fields);
        self.shared.other = Some(Scene {
            root: std::mem::replace(&mut self.root, active.root),
            views: std::mem::replace(&mut self.views, active.views),
            ui: std::mem::replace(&mut self.ui, active.ui),
            key: String::new(),
        });
        self.shared.elapsed = start.elapsed();
    }
}

#[test]
fn share_only_identical_trailing_decorations() {
    let mut a = Ui::default();
    a.button(
        [0; 4],
        "Go",
        onbit_core::Action::none().id("go"),
        Button::Normal,
    );
    a.text([0; 4], "same", Style::Body);
    let mut b = a.clone();
    b.dark = true;
    assert_eq!(compatible(&a, &b), 1);
    b.items[1].text.clear();
    assert_eq!(compatible(&a, &b), 0);
    b = a.clone();
    b.dark = true;
    b.items[0].kind = Kind::Field(true);
    assert_eq!(compatible(&a, &b), 0);
}
