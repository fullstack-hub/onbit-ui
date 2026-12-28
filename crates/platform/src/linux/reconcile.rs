//! Reuse mounted GTK controls when only their contents or geometry change.

use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_label_set_text(label: Ptr, text: Str);
    fn gtk_button_set_label(button: Ptr, text: Str);
    fn gtk_widget_get_parent(widget: Ptr) -> Ptr;
    fn gtk_widget_queue_resize(widget: Ptr);
}

fn compatible(next: &Item, old: &Item, moved: bool) -> bool {
    if next.action.is_empty() != old.action.is_empty() {
        return false;
    }
    if moved && (next.action.is_empty() || next.action != old.action) {
        return false;
    }
    (match (&next.kind, &old.kind) {
        (Kind::Text(_), Kind::Text(_))
        | (Kind::Icon(_, _), Kind::Icon(_, _))
        | (Kind::Box(_, _), Kind::Box(_, _))
        | (Kind::Btn(_), Kind::Btn(_)) => true,
        // The action identifies an editor document or a checkbox's value.
        // Retaining a focused editor across an action change would move its
        // GTK caret and IME preedit to a different document.
        (Kind::Field(new), Kind::Field(old)) => new == old,
        (Kind::Radio { group: new, .. }, Kind::Radio { group: old, .. }) => new == old,
        (Kind::Calendar(_), Kind::Calendar(_)) => next.action == old.action,
        (Kind::Range(a), Kind::Range(b)) => {
            next.action == old.action && a.min() == b.min() && a.max() == b.max()
        }
        (Kind::Switch(_), Kind::Switch(_)) => true,
        (Kind::Check(_), Kind::Check(_))
        | (Kind::Progress(_), Kind::Progress(_))
        | (Kind::IndeterminateProgress, Kind::IndeterminateProgress) => true,
        _ => false,
    }) && (!matches!(next.kind, Kind::Field(_) | Kind::Check(_)) || next.action == old.action)
}

/// First keep widgets that match exactly, including widgets shifted by an
/// insertion. Fill unclaimed slots with same-type controls that GTK can update.
pub(super) fn plan(next: &Ui, old: &Ui) -> Vec<Option<usize>> {
    let mut mapping = next.reuse_from(old);
    let mut used = vec![false; old.items.len()];
    for index in mapping.iter().flatten() {
        used[*index] = true;
    }
    for (i, hit) in mapping.iter_mut().enumerate() {
        if hit.is_none()
            && i < old.items.len()
            && !used[i]
            && next.place(i).0 == old.place(i).0
            && next.looks.contains_key(&i) == old.looks.contains_key(&i)
            && next.is_segment(i) == old.is_segment(i)
            && next.placeholders.contains_key(&i) == old.placeholders.contains_key(&i)
            && compatible(&next.items[i], &old.items[i], next.place(i) != old.place(i))
        {
            *hit = Some(i);
        }
    }
    mapping
}

impl Host {
    pub(super) unsafe fn resize_slot(&self, widget: Ptr, rect: [i32; 4]) {
        let stored = g_object_get_data(widget, RECT_KEY.as_ptr()).cast::<[i32; 4]>();
        *stored = rect;
        // GtkOverlay reads the stored rectangle from get-child-position.
        gtk_widget_queue_resize(gtk_widget_get_parent(widget));
    }

    pub(super) unsafe fn update_slot(
        &mut self,
        widget: Ptr,
        next: &Ui,
        i: usize,
        old_index: usize,
    ) {
        let item = &next.items[i];
        let old = &self.ui.items[old_index];
        let look = next.painted(i);
        let restyled = next.theme != self.ui.theme
            || look != self.ui.painted(old_index)
            || next.look_accent(i) != self.ui.look_accent(old_index);
        let shadow = next.shadows.get(&i);
        let rect = looks::slot(next, i);
        if looks::slot(&self.ui, old_index) != rect {
            self.resize_slot(widget, rect);
        }
        let label_changed = item.text != old.text;
        match &item.kind {
            Kind::NativeSurface(_) => show_surface(widget, item.rect),
            Kind::Text(style) => {
                if item.centered != old.centered {
                    gtk_label_set_xalign(widget, if item.centered { 0.5 } else { 0. });
                }
                if item.syntax.is_some()
                    && (label_changed
                        || restyled
                        || item.syntax != old.syntax
                        || item.kind != old.kind)
                {
                    highlight(widget, item, *style, next.theme);
                } else if label_changed || (item.syntax.is_none() && old.syntax.is_some()) {
                    gtk_label_set_text(widget, c(&item.text).as_ptr());
                }
                if item.kind != old.kind {
                    self.text_css(widget, *style);
                }
            }
            Kind::Box(fill, radius)
                if item.kind != old.kind || shadow != self.ui.shadows.get(&old_index) =>
            {
                self.panel_css(widget, *fill, *radius, shadow);
            }
            Kind::Btn(style) => {
                if item.action != old.action
                    || next.picker_part(i) != self.ui.picker_part(old_index)
                {
                    Self::choice_class(widget, next, item);
                }
                if item.kind != old.kind {
                    Self::align_button(gtk_bin_get_child(widget), *style);
                }
                if label_changed {
                    // gtk_button_set_label reconstructs its child. Keep the
                    // label attached to the button across text changes.
                    gtk_label_set_text(gtk_bin_get_child(widget), c(&item.text).as_ptr());
                }
                if item.kind != old.kind || restyled || next.dark != self.ui.dark {
                    self.style_button(widget, *style, next, i);
                }
            }
            Kind::Radio { .. } => {
                if label_changed {
                    gtk_button_set_label(widget, c(&item.text).as_ptr());
                    choices::bare(widget, &item.text);
                }
                if restyled {
                    self.style_radio(widget, next, i);
                }
            }
            Kind::Switch(on) => {
                if restyled {
                    self.style_switch(widget, next, i);
                }
                choices::set_toggle(widget, *on);
            }
            Kind::Check(on) => {
                if restyled {
                    self.look_mark(widget, next, i);
                }
                if label_changed {
                    gtk_button_set_label(widget, c(&item.text).as_ptr());
                    choices::bare(widget, &item.text);
                }
                if *on != (gtk_toggle_button_get_active(widget) != 0) {
                    gtk_toggle_button_set_active(widget, *on as i32);
                }
            }
            Kind::Field(_) => {
                if restyled {
                    self.style_entry(widget, next, i);
                }
                if label_changed {
                    gtk_entry_set_placeholder_text(widget, c(&item.text).as_ptr());
                }
                let text = self.model.value(&item.action);
                let native = CStr::from_ptr(gtk_entry_get_text(widget)).to_string_lossy();
                if fields::replaced(widget, text) && text != native {
                    // Setting identical text cancels GTK's IME preedit.
                    if next.edits_while_typing(&item.action) {
                        typing::replace_entry(widget, text);
                    } else {
                        editing::set_entry(widget, text);
                    }
                }
            }
            Kind::TextArea => {
                if restyled && let Some(look) = &look {
                    self.look_area(widget, look);
                }
                let value = self.model.value(&item.action);
                if fields::replaced(widget, value) {
                    if next.edits_while_typing(&item.action) {
                        typing::replace_area(widget, value);
                    } else {
                        editing::set_text(widget, value);
                    }
                }
            }
            Kind::Calendar(date) => {
                if item.kind != old.kind && calendar::value(widget) != Some(*date) {
                    calendar::set(widget, *date);
                }
            }
            Kind::Range(range) => {
                if next.theme != self.ui.theme {
                    self.style_slider(widget, next.theme);
                }
                let value = range.value(self.model.value(&item.action));
                if value != editing::slider_value(widget) {
                    editing::gtk_range_set_value(widget, f64::from(value));
                }
            }
            Kind::Icon(name, style) => {
                if let Some(icon) = next.vector_icon(name) {
                    items::vector_icon(widget, icon, *style, item.rect);
                } else if !self.icons.legacy || item.kind != old.kind || item.rect != old.rect {
                    let rendered =
                        self.icons
                            .set_icon(widget, name, item.rect[2].min(item.rect[3]), *style);
                    if !rendered {
                        self.icon_css(widget, *style);
                    }
                }
            }
            Kind::Progress(p) if item.kind != old.kind => {
                gtk_progress_bar_set_fraction(widget, p.clamp(0., 1.));
            }
            _ => {}
        }
        if next.picker_part(i) != self.ui.picker_part(old_index) {
            picker_accessibility(widget, next.picker_part(i));
        }
        // Inferring a name can scan all later siblings. Decorative items
        // never publish one to ATK.
        if let Some(accessibility) = takes_name(item)
            .then(|| next.accessible_name(i))
            .filter(|name| *name != self.ui.accessible_name(old_index))
        {
            let accessible = gtk_widget_get_accessible(widget);
            if !accessible.is_null() {
                atk_object_set_name(accessible, c(accessibility).as_ptr());
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn icon_paging_retains_mounted_controls() {
        let mut before = Ui::default();
        let mut after = Ui::default();
        for i in 0..25 {
            let icon = [i * 24, 0, 20, 20];
            let button = [i * 24, 20, 20, 20];
            before.icon(icon, "house", Style::Accent);
            after.icon(icon, "calendar", Style::Accent);
            before.button(
                button,
                "House",
                onbit_core::Action::none().id("house"),
                Button::Row,
            );
            after.button(
                button,
                "Calendar",
                onbit_core::Action::none().id("calendar"),
                Button::Row,
            );
        }
        assert_eq!(after.reuse_from(&before), vec![None; 50]);
        assert_eq!(plan(&after, &before), (0..50).map(Some).collect::<Vec<_>>());
    }

    #[test]
    fn selection_change_preserves_tab_widgets_and_keeps_exact_matches() {
        let mut before = Ui::default();
        before.button(
            [0, 0, 34, 24],
            "First",
            onbit_core::Action::none().id("first"),
            Button::Selected,
        );
        before.button(
            [35, 0, 34, 24],
            "Second",
            onbit_core::Action::none().id("second"),
            Button::Row,
        );
        let mut after = Ui::default();
        after.button(
            [0, 0, 34, 24],
            "First",
            onbit_core::Action::none().id("first"),
            Button::Row,
        );
        after.button(
            [35, 0, 34, 24],
            "Second",
            onbit_core::Action::none().id("second"),
            Button::Selected,
        );
        assert_eq!(plan(&after, &before), [Some(0), Some(1)]);

        after.items.insert(0, before.items[1].clone());
        assert_eq!(plan(&after, &before), [Some(1), None, None]);
    }

    #[test]
    fn geometry_update_reuses_mounted_action_without_transferring_input() {
        let mut before = Ui::default();
        before.field([0, 0, 100, 20], "Search", "query", false);
        before.field([0, 20, 100, 20], "Username", "user", false);
        let mut after = Ui::default();
        after.field([8, 0, 200, 20], "Filter", "query", false);
        after.field([0, 20, 100, 20], "New document", "name", false);
        assert_eq!(plan(&after, &before), [Some(0), None]);
    }

    #[test]
    fn a_surface_keeps_its_widget_by_name() {
        let mut before = Ui::default();
        before.native_surface([0, 0, 640, 360], "main");
        before.button(
            [8, 8, 80, 24],
            "Close",
            onbit_core::Action::none().id("close"),
            Button::Normal,
        );
        let mut after = Ui::default();
        after.panel([0, 0, 800, 40], Fill::Card, 0);
        after.native_surface([0, 40, 800, 560], "main");
        after.items.push(before.items[1].clone());
        assert_eq!(plan(&after, &before), [None, Some(0), Some(1)]);

        let mut other = Ui::default();
        other.native_surface([0, 0, 640, 360], "other");
        assert_eq!(plan(&other, &before), [None]);
    }

    use std::{cell::Cell, rc::Rc};

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_window_get_focus(window: Ptr) -> Ptr;
        fn gtk_window_set_focus(window: Ptr, focus: Ptr);
        fn gtk_events_pending() -> i32;
        fn gtk_main_iteration() -> i32;
        fn gtk_editable_select_region(editable: Ptr, start: i32, end: i32);
        fn gtk_editable_get_selection_bounds(editable: Ptr, start: *mut i32, end: *mut i32) -> i32;
    }
    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_get_name(object: Ptr) -> *const std::ffi::c_char;
    }

    /// Rows above the editors, and whether they have names.
    #[derive(Default)]
    struct Data {
        rows: Cell<i32>,
        named: Cell<bool>,
    }
    struct Form(Rc<Data>);
    impl Application for Form {
        fn title(&self) -> &str {
            "Editors"
        }
        fn size(&self) -> (i32, i32) {
            (420, 420)
        }
        fn value(&self, _: &str) -> &str {
            "1234"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let rows = self.0.rows.get();
            for row in 0..rows {
                ui.text([0, row * 30, 200, 30], "Row", Style::Body);
            }
            let (y, w) = (rows * 30, 200 + rows * 20);
            ui.field([0, y, w, 34], "Name", "name", false);
            ui.field([0, y + 40, w, 34], "Password", "password", true);
            ui.text_area([0, y + 80, w, 60], "Notes", "notes");
            if self.0.named.get() {
                ui.label_action("notes", "Release notes");
            }
            ui
        }
    }

    unsafe fn render(window: Ptr) -> Vec<Ptr> {
        let id = WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window");
        let widgets = in_window(id, || {
            HOST.with(|slot| {
                let mut slot = slot.borrow_mut();
                let host = slot.as_mut().expect("host");
                host.render();
                let first = host.ui.items.len() - 3;
                host.widgets[first..].to_vec()
            })
        })
        .expect("scope");
        while gtk_events_pending() != 0 {
            gtk_main_iteration();
        }
        widgets
    }

    /// Run by the GTK test that owns the thread.
    pub(crate) unsafe fn editors_stay_while_their_place_changes() {
        let data = Rc::new(Data::default());
        let window = insert_window(Box::new(Form(data.clone())), false);
        gtk_widget_show_all(window);
        let before = render(window);
        let text = gtk_bin_get_child(before[2]);
        for (at, &focus) in [before[0], before[1], text].iter().enumerate() {
            gtk_window_set_focus(window, focus);
            if at < 2 {
                gtk_editable_select_region(focus, 1, 3);
            }
            data.rows.set(if data.rows.get() == 0 { 3 } else { 0 });
            assert_eq!(render(window), before);
            assert_eq!(gtk_window_get_focus(window), focus);
            if at < 2 {
                let (mut start, mut end) = (0, 0);
                gtk_editable_get_selection_bounds(focus, &mut start, &mut end);
                assert_eq!((start, end), (1, 3));
            }
        }
        let name = || {
            let accessible = gtk_widget_get_accessible(text);
            CStr::from_ptr(atk_object_get_name(accessible)).to_string_lossy()
        };
        assert_eq!(name(), "Notes");
        data.named.set(true);
        render(window);
        assert_eq!(name(), "Release notes");
        data.named.set(false);
        render(window);
        assert_eq!(name(), "Notes");
        gtk_widget_destroy(window);
    }
}

pub(super) unsafe fn highlight(widget: Ptr, item: &Item, style: Style, theme: onbit_core::Theme) {
    use std::fmt::Write;
    unsafe extern "C" {
        fn gtk_label_set_markup(widget: Ptr, markup: Str);
    }
    let mut markup = String::new();
    item.styled_parts(theme, style, |text, ink| {
        let escaped = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        write!(markup, "<span foreground=\"#{ink:06x}\">{escaped}</span>").unwrap();
    });
    gtk_label_set_markup(widget, c(&markup).as_ptr());
}
