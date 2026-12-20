//! An opt-in, bounded set of native controls. The root owns the sibling
//! buttons. Inputs, labels, panels and the model always have a single owner.
use super::*;

#[derive(Default)]
pub(super) struct Buttons {
    pub(super) slots: Vec<(usize, Id)>,
    pending: bool,
    enabled: bool,
    pub(super) prepared: usize,
    pub(super) elapsed: std::time::Duration,
}
fn eligible(item: &Item) -> bool {
    matches!(
        item.kind,
        Kind::Btn(Button::Normal | Button::Primary | Button::Danger | Button::Row)
    ) && !item.text.trim().is_empty()
}
impl Host {
    pub(super) unsafe fn schedule_buttons(&mut self) {
        self.buttons.enabled = true;
        if !self.buttons.pending
            && self.buttons.slots.is_empty()
            && self.ui.items.iter().any(eligible)
        {
            self.buttons.pending = true;
            let _: () = msg_send![self.target,performSelector:sel!(prepareButtons:),withObject:self.target,afterDelay:0.080_f64];
        }
    }
    pub(super) unsafe fn prepare_buttons(&mut self) {
        self.buttons.pending = false;
        if !self.buttons.enabled || !self.buttons.slots.is_empty() || self.root.is_null() {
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
        self.buttons.enabled = allowed;
        if self.buttons.slots.is_empty() {
            return;
        }
        let switching = ui.dark != self.ui.dark;
        let focus: Id = msg_send![self.window, firstResponder];
        let compatible=allowed && self.ui.items.len()==ui.items.len()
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
            for (i, parked) in self.buttons.slots.drain(..) {
                let _: () = msg_send![parked, removeFromSuperview];
                let _: () = msg_send![self.views[i],setAppearance:null_mut::<Obj>()];
            }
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
