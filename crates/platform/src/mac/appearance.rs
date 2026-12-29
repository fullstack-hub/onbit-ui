//! An opt-in, bounded set of native controls. The root owns the sibling
//! buttons. Inputs, labels, panels and the model always have a single owner.
use super::*;

#[derive(Default)]
pub(super) struct Buttons {
    pub(super) slots: Vec<(usize, Id)>,
    pub(super) pending: bool,
    deadline: Option<std::time::Instant>,
    pub(super) prepared: usize,
    pub(super) elapsed: std::time::Duration,
}
fn eligible(item: &Item) -> bool {
    matches!(
        item.kind,
        Kind::Btn(Button::Normal | Button::Primary | Button::Danger | Button::Row)
    ) && !item.text.trim().is_empty()
}
impl Buttons {
    // A one-off change needs neither controls nor a wakeup. A stale
    // deadline is harmless and is replaced on the next transition.
    fn repeated(&mut self, now: Instant) -> bool {
        self.deadline
            .replace(now + IDLE)
            .is_some_and(|last| last > now)
    }
}

impl Host {
    unsafe fn button_timer(&mut self, delay: f64) {
        if !self.buttons.pending {
            self.buttons.pending = true;
            let _: () = msg_send![self.target,performSelector:sel!(prepareButtons:),withObject:self.target,afterDelay:delay];
        }
    }
    pub(super) unsafe fn schedule_buttons(&mut self) {
        if self.ui.looks.is_empty()
            && self.ui.items.iter().any(eligible)
            && self.buttons.repeated(Instant::now())
        {
            self.button_timer(0.080);
        }
    }
    pub(super) unsafe fn release_buttons(&mut self) {
        self.buttons.deadline = None;
        if self.buttons.pending {
            let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:self.target,selector:sel!(prepareButtons:),object:self.target];
            self.buttons.pending = false;
        }
        for (i, parked) in self.buttons.slots.drain(..) {
            let _: () = msg_send![parked, removeFromSuperview];
            let _: () = msg_send![self.views[i],setAppearance:null_mut::<Obj>()];
        }
    }
    pub(super) unsafe fn prepare_buttons(&mut self) {
        self.buttons.pending = false;
        let Some(deadline) = self.buttons.deadline else {
            return;
        };
        let Some(delay) = remaining(deadline, std::time::Instant::now()) else {
            self.release_buttons();
            return;
        };
        // One outstanding callback even during a long burst.
        self.button_timer(delay.as_secs_f64());
        if !self.buttons.slots.is_empty() || self.root.is_null() || !self.ui.looks.is_empty() {
            return;
        }
        let start = std::time::Instant::now();
        let current: Id = msg_send![self.root, effectiveAppearance];
        let other = if self.ui.dark {
            "NSAppearanceNameAqua"
        } else {
            "NSAppearanceNameDarkAqua"
        };
        let alternate: Id = msg_send![class!(NSAppearance),appearanceNamed:&*ns(other)];
        for (i, item) in self
            .ui
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| eligible(it))
            .take(40)
        {
            let live = self.views[i];
            let r: NSRect = msg_send![live, frame];
            let sibling = make_button(&self.ui, i, r, &ns(&item.text), false, self.target);
            let _: () = msg_send![sibling,setTag:i as isize];
            let _: () = msg_send![sibling,setAccessibilityIdentifier:&*ns(&item.action)];
            let _: () = msg_send![sibling,setHidden:true];
            let _: () = msg_send![sibling,setAppearance:alternate];
            let _: () = msg_send![live,setAppearance:current];
            // Keep both controls at the same z position relative to overlays.
            let _: () = msg_send![self.root,addSubview:sibling,positioned:1_isize,relativeTo:live];
            self.buttons.slots.push((i, sibling));
            self.buttons.prepared += 1;
        }
        self.buttons.elapsed += start.elapsed();
    }
    pub(super) unsafe fn sync_buttons(&mut self, ui: &Ui, allowed: bool) {
        if !allowed {
            self.release_buttons();
            return;
        }
        if self.buttons.slots.is_empty() {
            if self.buttons.deadline.is_some()
                && ui.dark == self.ui.dark
                && ui.items != self.ui.items
            {
                self.release_buttons();
            }
            return;
        }
        let switching = ui.dark != self.ui.dark;
        let focus: Id = msg_send![self.window, firstResponder];
        let compatible= self.ui.items.len()==ui.items.len()
            && self.buttons.slots.iter().all(|&(i,_)| {
                let before=&self.ui.items[i];
                let after=&ui.items[i];
                before==after && matches!(before.kind,Kind::Btn(style) if self.ui.theme.button_colors(style)==ui.theme.button_colors(style))
                    && (!switching || focus!=self.views[i])
            });
        // Reordering can detach a sibling even if its own button didn't move.
        if !compatible
            || ui
                .reuse_from(&self.ui)
                .iter()
                .enumerate()
                .any(|(i, m)| m.is_some_and(|j| i != j))
        {
            self.release_buttons();
        } else if switching {
            for (i, parked) in &mut self.buttons.slots {
                let live = &mut self.views[*i];
                let _: () = msg_send![*live,setHidden:true];
                let _: () = msg_send![*parked,setHidden:false];
                std::mem::swap(live, parked);
            }
        }
    }
}

use std::time::{Duration, Instant};
const IDLE: Duration = Duration::from_secs(2);
fn remaining(deadline: Instant, now: Instant) -> Option<Duration> {
    deadline
        .checked_duration_since(now)
        .filter(|d| !d.is_zero())
}
#[test]
fn idle_timer_respects_latest_transition() {
    let now = Instant::now();
    assert_eq!(remaining(now, now), None);
    assert_eq!(remaining(now, now + IDLE), None);
    assert_eq!(remaining(now + IDLE + IDLE, now + IDLE), Some(IDLE));
}

#[test]
fn isolated_changes_do_not_prepare_buttons() {
    let now = Instant::now();
    let mut b = Buttons::default();
    assert!(!b.repeated(now));
    assert!(!b.repeated(now + IDLE));
    assert!(b.repeated(now + IDLE + Duration::from_millis(250)));
    assert!(!b.repeated(now + IDLE * 3));
}
