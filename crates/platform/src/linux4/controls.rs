use super::*;
use gtk::{Orientation::Horizontal, Widget};
use std::collections::HashMap;

pub(super) struct Area {
    pub(super) view: gtk::ScrolledWindow,
    content: gtk::Fixed,
    rows: Vec<gtk::Fixed>,
}

impl Area {
    fn new(id: WindowId, key: String) -> Self {
        let content = gtk::Fixed::new();
        let view = gtk::ScrolledWindow::builder().child(&content).build();
        for (axis, adjust) in [view.hadjustment(), view.vadjustment()]
            .into_iter()
            .enumerate()
        {
            let key = key.clone();
            adjust.connect_value_changed(move |a| {
                with(id, |h| {
                    let Some(area) = h.ui.scrolls.iter_mut().find(|s| s.key == key) else {
                        return;
                    };
                    if area.offset[axis] == a.value() {
                        return;
                    }
                    area.offset[axis] = a.value();
                    h.hide_tip();
                    if h.scroll.report(&mut *h.model, &h.ui) {
                        h.render();
                    }
                });
            });
        }
        Self {
            view,
            content,
            rows: Vec::new(),
        }
    }

    // A row moves as a unit. Keep its native button, labels and icons
    // attached to their original parent while their row scrolls. Returns
    // true when no child needs to move, resize or change parents.
    fn layout_rows(
        &mut self,
        layout: &crate::row_slots::Layout<'_>,
        area: usize,
        old: &crate::row_slots::Layout<'_>,
        previous: Option<&ScrollArea>,
        slots: &[Option<usize>],
    ) -> bool {
        let Some(width) = layout.widths[area] else {
            for row in self.rows.drain(..) {
                self.content.remove(&row);
            }
            return false;
        };
        let ui = layout.ui;
        let s = &ui.scrolls[area];
        let mut old_rows: Vec<_> = self.rows.drain(..).map(Some).collect();
        let mut after = None;
        let old_width = previous.and_then(|a| a.items.len().checked_div(old_rows.len()));
        let mut unchanged = old_width == Some(width);
        for i in s.items.clone().step_by(width) {
            let hit = slots[i].and_then(|j| {
                let a = previous?;
                let step = old_width?;
                if !a.items.contains(&j) || !(j - a.items.start).is_multiple_of(step) {
                    return None;
                }
                let n = (j - a.items.start) / step;
                let row = old_rows[n].take()?;
                // An exact group retains its native parent and child order.
                unchanged = unchanged
                    && (0..width).all(|k| {
                        slots[i + k] == Some(j + k) && layout.place(i + k).1 == old.place(j + k).1
                    });
                Some((row, Some(a.relative(old.ui.items[j].rect))))
            });
            let (row, prior) = hit.unwrap_or_else(|| {
                unchanged = false;
                (gtk::Fixed::new(), None)
            });
            place(
                &self.content,
                row.upcast_ref(),
                s.relative(ui.items[i].rect),
                &mut after,
                prior,
            );
            self.rows.push(row);
        }
        for row in old_rows.into_iter().flatten() {
            self.content.remove(&row);
        }
        unchanged
    }

    fn layout(&self, s: &ScrollArea, old: Option<&ScrollArea>) {
        let policy = |on| {
            if on {
                gtk::PolicyType::Automatic
            } else {
                gtk::PolicyType::Never
            }
        };
        if old.is_none_or(|a| a.axes != s.axes) {
            self.view
                .set_policy(policy(s.axes.horizontal()), policy(s.axes.vertical()));
        }
        if old.is_none_or(|a| a.content != s.content) {
            self.content.set_size_request(s.content[0], s.content[1]);
        }
        self.scroll(s.offset);
    }
    fn scroll(&self, offset: [f64; 2]) {
        for (a, v) in [self.view.hadjustment(), self.view.vadjustment()]
            .into_iter()
            .zip(offset)
        {
            if a.value() != v {
                a.set_value(v);
            }
        }
    }
}

fn place(
    parent: &gtk::Fixed,
    w: &Widget,
    [x, y, width, height]: [i32; 4],
    after: &mut Option<Widget>,
    prior: Option<[i32; 4]>,
) {
    let current = w.parent();
    if current.as_ref() != Some(parent.upcast_ref()) {
        if let Some(old) = current.and_downcast::<gtk::Fixed>() {
            old.remove(w);
        }
        // Attach at the final position. Appending to a mapped GtkFixed
        // and then moving the child also reorders its accessibility node.
        w.insert_after(parent, after.as_ref());
        parent.move_(w, x.into(), y.into());
        size_widget(w, width, height, prior);
    } else {
        reposition(parent, w, [x, y, width, height], prior);
        if w.prev_sibling() != *after {
            w.insert_after(parent, after.as_ref());
        }
    }
    *after = Some(w.clone());
}

fn reposition(
    parent: &gtk::Fixed,
    w: &Widget,
    [x, y, width, height]: [i32; 4],
    prior: Option<[i32; 4]>,
) {
    if prior.is_none_or(|r| r[..2] != [x, y]) {
        // child_position() reflects the last allocation. A second render
        // before GTK's layout pass must compare with the requested position.
        parent.move_(w, x.into(), y.into());
    }
    size_widget(w, width, height, prior);
}

fn size_widget(w: &Widget, width: i32, height: i32, prior: Option<[i32; 4]>) {
    if prior.is_none_or(|r| r[2..] != [width, height]) {
        w.set_size_request(width.max(0), height.max(0));
        w.set_visible(width > 0 && height > 0);
    }
}

// GTK measures both a natural label and a zero-width ellipsized copy.
// A recycled single-line cell already has a width. Its current Pango
// layout tells us if the second measurement can be skipped.
fn row_ellipsis(label: &gtk::Label, width: i32) {
    use gtk::pango::EllipsizeMode::{End, None};
    let fits = width > 0 && label.width() == width && {
        let layout = label.layout();
        !layout.is_ellipsized() && layout.pixel_size().0 <= width
    };
    let mode = if fits { None } else { End };
    if label.ellipsize() != mode {
        label.set_ellipsize(mode);
    }
}

// GtkInscription changes text within fixed bounds without asking all
// ancestors to measure the widget again. Resolve it through
// GTK's type registry so the binary continues to load with GTK 4.6.
fn fixed_label() -> Option<Widget> {
    static TYPE: std::sync::OnceLock<glib::Type> = std::sync::OnceLock::new();
    let ty = *TYPE.get_or_init(|| gtk::Builder::new().type_from_name("GtkInscription"));
    if !ty.is_valid() {
        return None;
    }
    let widget = glib::Object::with_type(ty).downcast::<Widget>().ok()?;
    let overflow = glib::EnumClass::with_type(widget.find_property("text-overflow")?.value_type())?;
    widget.set_property_from_value(
        "text-overflow",
        &overflow.to_value_by_nick("ellipsize-end")?,
    );
    Some(widget)
}

// A caption that changes inside an already allocated button should only
// invalidate the text. Keep GtkButton's own label for initial measurement,
// multi-line captions and GTK versions without GtkInscription.
fn set_caption(button: &gtk::Button, item: &Item, old: Option<&Item>) {
    if !item.text.is_empty()
        && !item.text.contains(['\r', '\n'])
        && old.is_some_and(|prev| prev.rect[2..] == item.rect[2..])
        && button.width() > 0
        && button.height() > 0
    {
        if let Some(child) = button.child()
            && child.type_().name() == "GtkInscription"
        {
            child.set_property("text", &item.text);
            return;
        }
        if let Some(label) = fixed_label() {
            label.set_property("xalign", 0.5f32);
            label.set_property("text", &item.text);
            // mount() names the native button, including any label_action
            // override. Avoid a second announcement of its visual caption.
            label.set_accessible_role(gtk::AccessibleRole::Presentation);
            button.reset_relation(gtk::AccessibleRelation::LabelledBy);
            button.set_child(Some(&label));
            button.add_css_class("text-button");
            return;
        }
    }
    button.set_label(&item.text);
}

impl Host {
    pub(super) fn mount(&mut self, next: Ui) {
        #[cfg(feature = "diagnostics")]
        let _cost_reconcile = crate::timing::stage("reconcile");
        let focus = std::cell::LazyCell::new(|| gtk::prelude::GtkWindowExt::focus(&self.window));
        let pinned = |i: usize| {
            let widget = &self.widgets[i];
            widget.has_focus()
                || focus.as_ref() == Some(widget)
                || widget.state_flags().contains(gtk::StateFlags::ACTIVE)
        };
        let scale = self.window.scale_factor();
        let layout = crate::row_slots::Layout::new(&next);
        let prior_layout = crate::row_slots::Layout::new(&self.ui);
        let had_rows = prior_layout.widths.iter().any(Option::is_some);
        let shifted = layout.shifted(&prior_layout, pinned);
        let scrolling = shifted.is_some()
            && self.ui.theme == next.theme
            && self.icon_scale == scale
            && next.tooltips.is_empty()
            && self.ui.tooltips.is_empty()
            && self.ui.disabled.is_empty()
            && next.disabled.is_empty();
        let mut mapping = shifted.unwrap_or_else(|| {
            let mut mapping = crate::gtk_shared::plan(&next, &self.ui);
            crate::row_slots::recycle(&next, &self.ui, &mut mapping, pinned);
            // A fixed cell moving out of a uniform list can need markup or
            // wrapping again. Retire it through the normal widget removal path.
            if had_rows {
                for (i, saved) in mapping.iter_mut().enumerate() {
                    if let Some(j) = *saved
                        && matches!(next.items[i].kind, Kind::Text(_))
                        && next.scroll_of(i).is_none_or(|a| layout.widths[a].is_none())
                        && !self.widgets[j].is::<gtk::Label>()
                    {
                        *saved = None;
                    }
                }
            }
            mapping
        });
        // A recycled caption can stop being part of the button's name.
        // Restore a native, separately accessible label on that transition.
        let described = row_caption::decorations(&layout);
        if had_rows {
            for (i, slot) in mapping.iter_mut().enumerate() {
                if matches!(next.items[i].kind, Kind::Text(_))
                    && let Some(j) = *slot
                    && self.widgets[j].is::<row_caption::Caption>() != described[i]
                {
                    *slot = None;
                }
            }
        }
        if !scrolling
            || self.names.active()
                && (mapping.iter().any(Option::is_none) || !described.contains(&true))
        {
            self.names.flush();
        }
        // When a focused row leaves the virtual window GTK otherwise focuses
        // the first remaining button. GtkViewport then scrolls backwards to
        // that overscan row on every update. Keep focus in the same list,
        // without giving a recycled cell the old button's keyboard input.
        if had_rows
            && let Some(focused) = focus.as_ref()
            && focused.is::<gtk::Button>()
            && let Some(i) = self.widgets.iter().position(|w| w == focused)
            && let Some(a) = self.ui.scroll_of(i)
            && prior_layout.widths[a].is_some()
            && !mapping.contains(&Some(i))
            && next.scrolls.iter().any(|s| s.key == self.ui.scrolls[a].key)
        {
            gtk::prelude::GtkWindowExt::set_focus(&self.window, Some(&self.areas[a].view));
        }
        row_shift::rotate(&next, &self.ui, &mut mapping, pinned, |rows, left| {
            // Moving the leading rows to the end avoids reordering every
            // surviving sibling in place(). Backward shifts already do this.
            if left < rows.len() - left {
                if let Some(a) = self.ui.scroll_of(rows.start)
                    && let Some(width) = prior_layout.widths[a]
                {
                    let wrappers = &self.areas[a];
                    if rows == self.ui.scrolls[a].items && left.is_multiple_of(width) {
                        for child in wrappers.rows[..left / width].iter().rev() {
                            child.insert_after(&wrappers.content, wrappers.rows.last());
                        }
                    }
                    return;
                }
                let last = &self.widgets[rows.end - 1];
                if let Some(parent) = last.parent() {
                    for w in self.widgets[rows.start..rows.start + left].iter().rev() {
                        w.insert_after(&parent, Some(last));
                    }
                }
            }
        });
        #[cfg(feature = "diagnostics")]
        drop(_cost_reconcile);
        #[cfg(feature = "diagnostics")]
        let _cost_areas = crate::timing::stage("areas");
        let mut old: Vec<_> = self.widgets.drain(..).map(Some).collect();
        let mut areas: Vec<_> = self.areas.drain(..).map(Some).collect();
        // In a flat, unchanged sequence the native parent and every
        // sibling are already correct, even when all rectangles move.
        let flat = self.ui.scrolls.is_empty()
            && next.scrolls.is_empty()
            && mapping.iter().enumerate().all(|(i, &k)| k == Some(i));
        let mut previous = None;
        let mut children = vec![None; next.scrolls.len()];
        let mut seen = vec![false; next.scrolls.len()];
        let mut prior_areas = Vec::with_capacity(next.scrolls.len());
        for (index, s) in next.scrolls.iter().enumerate() {
            let prior = self
                .ui
                .scrolls
                .iter()
                .position(|a| a.key == s.key)
                .and_then(|i| areas[i].take().map(|area| (area, &self.ui.scrolls[i])));
            let (mut area, old_area) = match prior {
                Some((a, old)) => (a, Some(old)),
                None => (Area::new(self.id, s.key.clone()), None),
            };
            area.layout(s, old_area);
            let children_in_place =
                area.layout_rows(&layout, index, &prior_layout, old_area, &mapping);
            prior_areas.push((old_area.map(|a| a.rect), children_in_place));
            self.areas.push(area);
        }
        for a in areas.into_iter().flatten() {
            self.canvas.remove(&a.view);
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_areas);
        #[cfg(feature = "diagnostics")]
        let _cost_items = crate::timing::stage("items");
        // Remove retired widgets before comparing sibling order. A single
        // removed banner would otherwise make every following sibling look
        // misplaced and cause GTK to move them all around the banner.
        if mapping.len() < old.len() || (!flat && mapping.iter().flatten().count() < old.len()) {
            let mut keep = vec![false; old.len()];
            for &k in mapping.iter().flatten() {
                keep[k] = true;
            }
            for (slot, keep) in old.iter_mut().zip(keep) {
                if !keep && let Some(w) = slot.take() {
                    self.styles.installed.remove(&w);
                    if let Some(p) = w.parent().and_downcast::<gtk::Fixed>() {
                        p.remove(&w);
                    }
                }
            }
        }
        // A reused radio stays in its native group. Choose a surviving
        // member first so even a new leading button joins the existing group.
        let mut groups = HashMap::new();
        for (item, prior) in next.items.iter().zip(&mapping) {
            if let Kind::Radio { group, .. } = &item.kind
                && let Some(widget) = prior.and_then(|k| old[k].as_ref())
            {
                groups
                    .entry(group)
                    .or_insert_with(|| widget.downcast_ref::<gtk::CheckButton>().unwrap().clone());
            }
        }
        let mut changing_caption = None;
        for (i, item) in next.items.iter().enumerate() {
            let reuse = mapping[i];
            let widget = reuse.and_then(|k| old[k].take()).unwrap_or_else(|| {
                #[cfg(feature = "diagnostics")]
                let _cost_create = crate::timing::stage("create");
                if described[i] {
                    return glib::Object::new::<row_caption::Caption>().upcast();
                }
                if matches!(item.kind, Kind::Text(_))
                    && next
                        .scroll_of(i)
                        .is_some_and(|a| layout.widths[a].is_some())
                    && let Some(label) = fixed_label()
                {
                    return label;
                }
                self.create(item)
            });
            let prior_rect = || reuse.map(|k| prior_layout.place(k).1);
            if let Some(area) = next.scroll_of(i) {
                let slot = &self.areas[area];
                let s = &next.scrolls[area];
                let (prior_bounds, children_in_place) = prior_areas[area];
                if !seen[area] {
                    place(
                        &self.canvas,
                        slot.view.upcast_ref(),
                        s.rect,
                        &mut previous,
                        prior_bounds,
                    );
                    seen[area] = true;
                }
                // A verified shift retains the row's button name, placement
                // and style. An empty decoration can still derive its spoken
                // name from other items, so it takes the normal update path.
                if scrolling
                    && children_in_place
                    && reuse.is_some_and(|j| self.ui.items[j] == *item)
                    && (matches!(item.kind, Kind::Btn(_)) || !item.text.trim().is_empty())
                {
                    self.widgets.push(widget);
                    continue;
                }
                if scrolling
                    && children_in_place
                    && let Some(j) = reuse
                    && item.kind == self.ui.items[j].kind
                    && item.centered == self.ui.items[j].centered
                {
                    // shifted() has checked the complete row, focus and
                    // geometry. Only its contents can have changed.
                    match &item.kind {
                        Kind::Btn(_)
                            if layout.widths[area].is_some_and(|width| {
                                described[i + 1..i + width].contains(&true)
                            }) =>
                        {
                            self.names.rename(&widget, next.accessible_name(i));
                            self.widgets.push(widget);
                            continue;
                        }
                        Kind::Text(_) if described[i] => {
                            if item.text != self.ui.items[j].text {
                                widget
                                    .downcast_ref::<row_caption::Caption>()
                                    .unwrap()
                                    .set(&item.text);
                            }
                            self.widgets.push(widget);
                            continue;
                        }
                        Kind::Icon(..) if self.ui.accessible_name(j) == next.accessible_name(i) => {
                            self.widgets.push(widget);
                            continue;
                        }
                        _ => {}
                    }
                }
                if !children_in_place {
                    let parent = if let Some(width) = layout.widths[area] {
                        let n = i - s.items.start;
                        if n.is_multiple_of(width) {
                            children[area] = None;
                        }
                        &slot.rows[n / width]
                    } else {
                        &slot.content
                    };
                    place(
                        parent,
                        &widget,
                        layout.place(i).1,
                        &mut children[area],
                        prior_rect(),
                    );
                }
            } else if flat {
                reposition(
                    &self.canvas,
                    &widget,
                    item.rect,
                    Some(self.ui.items[i].rect),
                );
            } else {
                place(
                    &self.canvas,
                    &widget,
                    item.rect,
                    &mut previous,
                    prior_rect(),
                );
            }
            if reuse.is_none()
                && let Kind::Radio { group, .. } = &item.kind
            {
                let b = widget.downcast_ref::<gtk::CheckButton>().unwrap();
                if let Some(first) = groups.get(group) {
                    b.set_group(Some(first));
                } else {
                    groups.insert(group, b.clone());
                }
            }
            let prior = reuse.map(|k| &self.ui.items[k]);
            if prior != Some(item)
                || (scale != self.icon_scale && matches!(item.kind, Kind::Icon(..)))
                || matches!(
                    item.kind,
                    Kind::Check(_)
                        | Kind::Radio { .. }
                        | Kind::Switch(_)
                        | Kind::Range(_)
                        | Kind::Field(_)
                        | Kind::TextArea
                )
            {
                if matches!(item.kind, Kind::Btn(_))
                    && prior.is_some_and(|old| old.text != item.text && old.rect == item.rect)
                {
                    changing_caption = Some(i);
                }
                self.update(&widget, &next, i, prior, scale);
            }
            if let Some(k) = reuse
                && had_rows
                && matches!(item.kind, Kind::Text(_))
                && widget.is::<gtk::Label>()
                && self
                    .ui
                    .scroll_of(k)
                    .is_some_and(|a| prior_layout.widths[a].is_some())
            {
                let old = &self.ui.items[k];
                let label = widget.downcast_ref::<gtk::Label>().unwrap();
                if old.kind != item.kind
                    || old.rect[2] != item.rect[2]
                    || self.icon_scale != scale
                    || self.ui.theme != next.theme
                    || next.scroll_of(i).is_none_or(|a| layout.widths[a].is_none())
                {
                    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                } else if old.text != item.text {
                    row_ellipsis(label, item.rect[2]);
                }
            }
            if reuse.is_none_or(|k| {
                // State-only changes such as a progress value do not affect
                // the CSS. Painted controls already include their theme.
                (matches!(
                    item.kind,
                    Kind::Btn(_) | Kind::Icon(..) | Kind::Box(..) | Kind::Text(_)
                ) && self.ui.items[k].kind != item.kind)
                    || (self.ui.theme != next.theme && canvas_label(&item.kind))
                    || self.ui.painted(k) != next.painted(i)
                    || self.ui.shadows.get(&k) != next.shadows.get(&i)
            }) {
                #[cfg(feature = "diagnostics")]
                let _cost_style = crate::timing::stage("style");
                style(&widget, &next, i, &mut self.styles);
            }
            if reuse.is_none_or(|k| self.ui.item_opacity(k) != next.item_opacity(i)) {
                widget.set_opacity(next.item_opacity(i));
            }
            if reuse.is_none_or(|k| self.ui.is_enabled(k) != next.is_enabled(i)) {
                widget.set_sensitive(next.is_enabled(i));
            }
            if described[i] {
                self.widgets.push(widget);
                continue;
            }
            if self.names.active() && matches!(item.kind, Kind::Btn(_)) {
                self.names.restore(&widget);
            }
            let label = next.accessible_name(i);
            let tooltip = next.control_tooltip(i);
            let description = tooltip.unwrap_or("");
            // Both native text widgets set their accessible label on text
            // changes. Override that value only if the spoken name differs.
            let label_changed = if matches!(item.kind, Kind::Text(_))
                && prior.is_none_or(|old| old.text != item.text)
            {
                item.text.is_empty() || label != item.text
            } else {
                reuse.is_none_or(|k| self.ui.accessible_name(k) != label)
            };
            let description_changed = reuse.is_none_or(|k| self.ui.control_tooltip(k) != tooltip);
            let label_changed = match (self.caption.as_mut(), widget.downcast_ref::<gtk::Button>())
            {
                (Some(layer), Some(button)) => layer.update_name(
                    button,
                    label,
                    label_changed,
                    next.action_name(&item.action).is_some(),
                ),
                _ => label_changed,
            };
            match (label_changed, description_changed) {
                (true, true) => widget.update_property(&[
                    gtk::accessible::Property::Label(label),
                    gtk::accessible::Property::Description(description),
                ]),
                (true, false) => widget.update_property(&[gtk::accessible::Property::Label(label)]),
                (false, true) => {
                    widget.update_property(&[gtk::accessible::Property::Description(description)])
                }
                (false, false) => {}
            }
            self.widgets.push(widget);
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_items);
        self.names.schedule(self.id);
        #[cfg(feature = "diagnostics")]
        let _cost_sync = crate::timing::stage("sync");
        for (i, a) in self.areas.iter().enumerate() {
            if !seen[i] {
                place(
                    &self.canvas,
                    a.view.upcast_ref(),
                    next.scrolls[i].rect,
                    &mut previous,
                    prior_areas[i].0,
                );
            }
        }
        if self.ui.theme != next.theme || self.ui.items.is_empty() {
            let color = next.theme.fill(Fill::Canvas);
            css(
                &self.canvas,
                format!("* {{background-color:#{color:06x};}}"),
                &mut self.styles,
            );
        }
        // Remember the current index for each editor. Pruning a page with
        // many fields then takes a single lookup per key, not a full scan.
        for (i, item) in next.items.iter().enumerate() {
            if matches!(item.kind, Kind::Field(_) | Kind::TextArea) {
                let value = self.model.value(&item.action);
                if let Some((index, text)) = self.seen.get_mut(&item.action) {
                    *index = i;
                    if value != text {
                        value.clone_into(text);
                    }
                } else {
                    self.seen.insert(item.action.clone(), (i, value.to_owned()));
                }
            }
        }
        self.seen.retain(|key, (i, _)| {
            next.items.get(*i).is_some_and(|item| {
                matches!(item.kind, Kind::Field(_) | Kind::TextArea) && item.action == *key
            })
        });
        self.dirty.retain(|key| self.seen.contains_key(key));
        if changing_caption
            .and_then(|i| self.refresh_caption(&next, i))
            .is_none()
        {
            self.caption = None;
        }
        self.icon_scale = scale;
        self.ui = next;
        crate::focus::buttons::sync(
            &self.ui,
            self.widgets.iter().map(|w| w.as_ptr() as usize).enumerate(),
        );
    }

    fn create(&self, item: &Item) -> Widget {
        let id = self.id;
        let click = move |widget: &Widget| {
            with(id, |h| h.activate(widget));
        };
        match &item.kind {
            Kind::Text(_) => gtk::Label::builder()
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build()
                .upcast(),
            Kind::Box(..) => gtk::Box::new(Horizontal, 0).upcast(),
            Kind::Image(_) => gtk::Picture::builder()
                .can_shrink(true)
                // Core already computed the destination for contain or stretch.
                // GTK 4.6 uses this property for the equivalent of ContentFit::Fill.
                .keep_aspect_ratio(false)
                .build()
                .upcast(),
            Kind::Icon(..) => gtk::Image::new().upcast(),
            Kind::Btn(_) => {
                let b = gtk::Button::new();
                b.connect_clicked(move |w| click(w.upcast_ref()));
                b.upcast()
            }
            Kind::Check(_) | Kind::Radio { .. } => {
                let b = gtk::CheckButton::new();
                b.connect_toggled(move |w| {
                    with(id, |h| {
                        if let Some(i) = h.index(w.upcast_ref())
                            && (w.is_active() || !matches!(h.ui.items[i].kind, Kind::Radio { .. }))
                        {
                            h.activate(w.upcast_ref());
                        }
                    });
                });
                b.upcast()
            }
            Kind::Switch(_) => {
                let b = gtk::Switch::new();
                b.connect_active_notify(move |w| click(w.upcast_ref()));
                b.upcast()
            }
            Kind::Field(secret) => {
                let e = gtk::Entry::new();
                e.set_visibility(!*secret);
                e.set_width_chars(1);
                e.connect_activate(move |w| click(w.upcast_ref()));
                e.connect_changed(move |w| changed(id, w.upcast_ref()));
                e.upcast()
            }
            Kind::TextArea => {
                let v = gtk::TextView::new();
                v.set_wrap_mode(gtk::WrapMode::WordChar);
                let root = gtk::ScrolledWindow::builder().child(&v).build();
                let weak = root.downgrade();
                v.buffer().connect_changed(move |_| {
                    if let Some(w) = weak.upgrade() {
                        changed(id, w.upcast_ref());
                    }
                });
                root.upcast()
            }
            Kind::Calendar(_) => {
                let v = gtk::Calendar::new();
                v.connect_day_selected(move |w| click(w.upcast_ref()));
                v.upcast()
            }
            Kind::Range(range) => {
                let v =
                    gtk::Scale::with_range(Horizontal, range.min().into(), range.max().into(), 1.);
                v.set_draw_value(false);
                v.connect_value_changed(move |w| click(w.upcast_ref()));
                v.upcast()
            }
            Kind::Progress(_) | Kind::IndeterminateProgress => gtk::ProgressBar::new().upcast(),
            Kind::NativeSurface(name) => {
                let v = gtk::DrawingArea::new();
                surface::created(name, handle(&v));
                v.upcast()
            }
            Kind::Tree(tree) => tree_view(id, tree),
        }
    }
    pub(super) fn update(&self, w: &Widget, ui: &Ui, i: usize, old: Option<&Item>, scale: i32) {
        let item = &ui.items[i];
        match &item.kind {
            Kind::Text(_) => {
                if let Some(cell) = w.downcast_ref::<row_caption::Caption>() {
                    if old.is_none_or(|previous| previous.text != item.text) {
                        cell.set(&item.text);
                    }
                    return;
                }
                let Some(v) = w.downcast_ref::<gtk::Label>() else {
                    if old.is_none_or(|previous| previous.text != item.text) {
                        w.set_property("text", &item.text);
                    }
                    if old.is_none_or(|p| p.centered != item.centered) {
                        w.set_property("xalign", if item.centered { 0.5f32 } else { 0f32 });
                    }
                    return;
                };
                if old.is_none_or(|previous| previous.text != item.text) {
                    v.set_label(&item.text);
                }
                if old.is_none_or(|previous| previous.centered != item.centered) {
                    v.set_xalign(if item.centered { 0.5 } else { 0. });
                }
                if old.is_none_or(|previous| previous.syntax != item.syntax) {
                    let attrs = item.syntax.as_ref().map(|spans| {
                        let attrs = gtk::pango::AttrList::new();
                        for (range, s) in spans.iter() {
                            let rgb = s.rgb();
                            let ch = |shift: u32| (((rgb >> shift) & 255) * 257) as u16;
                            let mut attr =
                                gtk::pango::AttrColor::new_foreground(ch(16), ch(8), ch(0));
                            attr.set_start_index(range.start as u32);
                            attr.set_end_index(range.end as u32);
                            attrs.insert(attr);
                        }
                        attrs
                    });
                    v.set_attributes(attrs.as_ref());
                }
            }
            Kind::Btn(_) => {
                if old.is_none_or(|previous| previous.text != item.text) {
                    let button = w.downcast_ref::<gtk::Button>().unwrap();
                    let deferred = !item.text.is_empty()
                        && !item.text.contains(['\r', '\n'])
                        && old.is_some_and(|prior| prior.rect[2..] == item.rect[2..])
                        && self
                            .caption
                            .as_ref()
                            .is_some_and(|layer| layer.defer(button, &item.text));
                    if !deferred {
                        set_caption(button, item, old);
                    }
                }
            }
            Kind::Check(on) | Kind::Radio { on, .. } => {
                let c = w.downcast_ref::<gtk::CheckButton>().unwrap();
                if old.is_none_or(|prev| prev.text != item.text) {
                    c.set_label(Some(&item.text));
                }
                let mixed = ui.is_mixed(i);
                if c.is_inconsistent() != mixed {
                    c.set_inconsistent(mixed);
                }
                if c.is_active() != *on {
                    c.set_active(*on);
                }
            }
            Kind::Switch(on) => {
                let switch = w.downcast_ref::<gtk::Switch>().unwrap();
                if switch.is_active() != *on {
                    switch.set_active(*on);
                }
            }
            Kind::Field(_) | Kind::TextArea => {
                let value = self.model.value(&item.action);
                let reset =
                    old.is_none() || self.seen.get(&item.action).is_none_or(|(_, s)| s != value);
                if let Some(e) = w.downcast_ref::<gtk::Entry>() {
                    if old.is_none_or(|prev| prev.text != item.text) {
                        e.set_placeholder_text(Some(&item.text));
                    }
                    let editable = !ui.is_read_only(i);
                    if e.is_editable() != editable {
                        e.set_editable(editable);
                    }
                    if reset && e.text().as_str() != value {
                        let before: Vec<_> = e.text().chars().collect();
                        let caret = crate::typing::caret(
                            &before,
                            &value.chars().collect::<Vec<_>>(),
                            e.position() as usize,
                        );
                        e.set_text(value);
                        e.set_position(caret as i32);
                    }
                } else if let Some(v) = editor(w) {
                    let editable = !ui.is_read_only(i);
                    if v.is_editable() != editable {
                        v.set_editable(editable);
                    }
                    if reset && field_text(w).as_deref() != Some(value) {
                        v.buffer().set_text(value);
                    }
                }
            }
            Kind::Range(range) => {
                let scale = w.downcast_ref::<gtk::Scale>().unwrap();
                let value = f64::from(range.value(self.model.value(&item.action)));
                if scale.value() != value {
                    scale.set_value(value);
                }
            }
            Kind::Progress(f) => w
                .downcast_ref::<gtk::ProgressBar>()
                .unwrap()
                .set_fraction(f.clamp(0., 1.)),
            Kind::IndeterminateProgress => w.downcast_ref::<gtk::ProgressBar>().unwrap().pulse(),
            Kind::Calendar(d) => {
                if let Ok(day) = glib::DateTime::from_local(
                    d.year().into(),
                    d.month().into(),
                    d.day().into(),
                    12,
                    0,
                    0.,
                ) {
                    w.downcast_ref::<gtk::Calendar>().unwrap().select_day(&day);
                }
            }
            Kind::Image(raster) => {
                if old.is_none_or(|o| o.kind != item.kind) {
                    w.downcast_ref::<gtk::Picture>()
                        .unwrap()
                        .set_paintable(Some(&texture(raster)));
                }
            }
            Kind::Icon(name, s) => {
                // A vector name includes the artwork. Its texture survives
                // movement but must follow size, tint and monitor scale.
                let vector = ui.vector_icon(name);
                if old.is_some_and(|prior| {
                    prior.kind == item.kind && prior.rect[2..] == item.rect[2..]
                }) && self.ui.theme == ui.theme
                    && self.icon_scale == scale
                    && vector.is_some() == self.ui.vector_icon(name).is_some()
                {
                    return;
                }
                let image = w.downcast_ref::<gtk::Image>().unwrap();
                let [_, _, width, height] = item.rect;
                image.set_pixel_size(width.min(height).max(1));
                if let Some(icon) = vector {
                    let raster =
                        crate::vector::raster(icon, width * scale, height * scale, s.rgb());
                    image.set_paintable(raster.as_ref().map(texture).as_ref());
                } else {
                    let theme = gtk::IconTheme::for_display(&WidgetExt::display(w));
                    let resolved = Icon::from_name(name)
                        .and_then(|i| {
                            crate::gtk_shared::names(i)
                                .iter()
                                .copied()
                                .find(|n| theme.has_icon(n))
                        })
                        .unwrap_or(name);
                    if width == height
                        && crate::gtk_shared::in_rows(ui, i)
                        && let Some(texture) =
                            row_symbol(&theme, resolved, width, scale, s.rgb(), w.direction())
                    {
                        image.set_paintable(Some(&texture));
                    } else {
                        image.set_icon_name(Some(resolved));
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn index(&self, w: &Widget) -> Option<usize> {
        self.widgets.iter().position(|v| v == w)
    }
    pub(super) fn commit_fields(&mut self) {
        if self.dirty.is_empty() {
            return;
        }
        for (i, item) in self.ui.items.iter().enumerate() {
            if matches!(item.kind, Kind::Field(_) | Kind::TextArea)
                && self.dirty.remove(&item.action)
                && let Some(text) = field_text(&self.widgets[i])
                && self.model.value(&item.action) != text
            {
                self.model.edit(&item.action, text);
            }
        }
    }
    pub(super) fn activate(&mut self, w: &Widget) {
        let Some(i) = self.index(w) else { return };
        self.commit_fields();
        let item = &self.ui.items[i];
        match item.kind {
            Kind::Range(range) => {
                let v = w.downcast_ref::<gtk::Scale>().unwrap().value().round() as i32;
                if v == range.value(self.model.value(&item.action)) {
                    return;
                }
                self.model.edit(&item.action, v.to_string());
            }
            Kind::Calendar(old) => {
                let d = w.downcast_ref::<gtk::Calendar>().unwrap().date();
                let Some(date) =
                    forms::Date::new(d.year() as u16, d.month() as u8, d.day_of_month() as u8)
                else {
                    return;
                };
                if date == old {
                    return;
                }
                self.model.edit(&item.action, date.to_string());
            }
            _ => {}
        }
        self.dispatch(item.event());
    }
    pub(super) fn apply_focus(&mut self) {
        let Some(request) = crate::focus::take() else {
            return;
        };
        if request.targets_window() {
            gtk::prelude::GtkWindowExt::set_focus(&self.window, None::<&Widget>);
            return;
        }
        let Some((i, scroll)) = crate::focus::resolve(&self.ui, &request) else {
            return;
        };
        if let Some((i, pos)) = scroll {
            self.areas[i].scroll(pos);
        }
        let widget = &self.widgets[i];
        if self.ui.takes_keyboard(i) {
            gtk::prelude::GtkWindowExt::set_focus(&self.window, None::<&Widget>);
        } else if let Some(v) = editor(widget) {
            v.grab_focus();
            let b = v.buffer();
            if request.select_all {
                b.select_range(&b.start_iter(), &b.end_iter());
            } else {
                b.place_cursor(&b.end_iter());
            }
        } else {
            widget.grab_focus();
            if let Some(e) = widget.downcast_ref::<gtk::Entry>() {
                if request.select_all {
                    e.select_region(0, -1);
                } else {
                    e.set_position(-1);
                }
            }
        }
    }
}
fn editor(w: &Widget) -> Option<gtk::TextView> {
    w.downcast_ref::<gtk::ScrolledWindow>()?
        .child()?
        .downcast()
        .ok()
}
fn field_text(w: &Widget) -> Option<String> {
    if let Some(e) = w.downcast_ref::<gtk::Entry>() {
        return Some(e.text().to_string());
    }
    let b = editor(w)?.buffer();
    Some(b.text(&b.start_iter(), &b.end_iter(), true).to_string())
}
fn changed(id: WindowId, w: &Widget) {
    let pending = with(id, |h| {
        let item = &h.ui.items[h.index(w)?];
        h.dirty.insert(item.action.clone());
        (h.ui.edits_while_typing(&item.action) || h.ui.filtering_choice(&item.action))
            .then(|| w.downgrade())
    })
    .flatten();
    if let Some(weak) = pending {
        glib::idle_add_local_once(move || {
            if let Some(w) = weak.upgrade() {
                with(id, |h| {
                    if let Some(i) = h.index(&w)
                        && let Some(text) = field_text(&w)
                    {
                        let key = &h.ui.items[i].action;
                        if text != h.model.value(key) {
                            h.model.edit(key, text);
                            h.render();
                        }
                    }
                });
            }
        });
    }
}

fn texture_bytes(r: &media::Raster) -> glib::Bytes {
    // GDK can retain these bytes after the UI drops the source. The Raster
    // clone shares immutable pixels, and recoloring uses copy-on-write.
    struct Pixels(media::Raster);
    impl AsRef<[u8]> for Pixels {
        fn as_ref(&self) -> &[u8] {
            self.0.rgba()
        }
    }
    glib::Bytes::from_owned(Pixels(r.clone()))
}

#[test]
fn texture_bytes_keep_the_original_rgba_alive_without_copying() {
    let data = [21, 23, 45, 123, 4, 5, 6, 255];
    let raster = media::Raster::from_rgba(2, 1, data.to_vec()).unwrap();
    let bytes = texture_bytes(&raster);
    assert_eq!(bytes.as_ref().as_ptr(), raster.rgba().as_ptr());
    drop(raster);
    assert_eq!(bytes.as_ref(), data);
}

// GTK's Cairo renderer otherwise applies a symbolic icon's color matrix on
// every scroll. Keep just the finished pixels in the existing GtkImage.
fn row_symbol(
    theme: &gtk::IconTheme,
    name: &str,
    size: i32,
    scale: i32,
    color: u32,
    direction: gtk::TextDirection,
) -> Option<gdk::MemoryTexture> {
    let px = size.checked_mul(scale)?;
    if !(1..=128).contains(&px) {
        return None;
    }
    let icon = theme.lookup_icon(
        name,
        &[],
        size,
        scale,
        direction,
        gtk::IconLookupFlags::empty(),
    );
    if !icon.is_symbolic() {
        return None;
    }
    // Adjacent rows often use the very same symbolic icon. Keep at most
    // one weak reference to its pixels. Theme changes replace the paintable.
    type Symbol = (
        gtk::IconPaintable,
        i32,
        u32,
        glib::WeakRef<gdk::MemoryTexture>,
    );
    thread_local! { static LAST: RefCell<Option<Symbol>> = const { RefCell::new(None) }; }
    if let Some(texture) = LAST.with_borrow(|last| {
        let (saved, side, rgb, weak) = last.as_ref()?;
        if *saved == icon && *side == px && *rgb == color {
            weak.upgrade()
        } else {
            None
        }
    }) {
        return Some(texture);
    }
    let image = symbol_texture(&icon, size, scale, color)?;
    LAST.replace(Some((icon, px, color, image.downgrade())));
    Some(image)
}

fn symbol_texture(
    icon: &gtk::IconPaintable,
    size: i32,
    scale: i32,
    color: u32,
) -> Option<gdk::MemoryTexture> {
    let px = size * scale;
    // Avoid loading a second SVG engine for a local, single-color symbol.
    #[cfg(feature = "svg")]
    if let Some(path) = icon.file().and_then(|f| f.path())
        && path.extension().is_some_and(|ext| ext == "svg")
        && let Ok(meta) = path.metadata()
        && meta.is_file()
        && meta.len() <= 32 * 1024
        && let Ok(text) = std::fs::read_to_string(path)
        && let Some(raster) = media::Image::symbolic_svg(&text, px as usize, color)
    {
        return Some(texture(&raster));
    }
    let [r, g, b] = [16, 8, 0].map(|n| ((color >> n) & 0xffu32) as f32 / 255.);
    let snapshot = gtk::Snapshot::new();
    icon.snapshot_symbolic(
        &snapshot,
        size.into(),
        size.into(),
        &[gdk::RGBA::new(r, g, b, 1.)],
    );
    let node = snapshot.to_node()?;
    let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, px, px).ok()?;
    surface.set_device_scale(scale.into(), scale.into());
    node.draw(&gtk::cairo::Context::new(&surface).ok()?);
    let stride = surface.stride() as usize;
    let bytes = glib::Bytes::from_owned(surface.take_data().ok()?);
    let format = if cfg!(target_endian = "little") {
        gdk::MemoryFormat::B8g8r8a8Premultiplied
    } else {
        gdk::MemoryFormat::A8r8g8b8Premultiplied
    };
    Some(gdk::MemoryTexture::new(px, px, format, &bytes, stride))
}

pub(crate) fn texture(r: &media::Raster) -> gdk::MemoryTexture {
    let (w, h) = r.dimensions();
    gdk::MemoryTexture::new(
        w as i32,
        h as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &texture_bytes(r),
        4 * w,
    )
}

fn tree_view(id: WindowId, tree: &data::Tree) -> Widget {
    fn rows(
        id: WindowId,
        root: &gtk::ScrolledWindow,
        container: &gtk::Box,
        nodes: &[data::TreeNode<String>],
        tree: &data::Tree,
    ) {
        for node in nodes {
            let b = gtk::Button::with_label(&node.label);
            b.add_css_class("flat");
            let weak = root.downgrade();
            let key = node.key.clone();
            b.connect_clicked(move |_| {
                if let Some(root) = weak.upgrade() {
                    with(id, |h| {
                        if let Some(i) = h.index(root.upcast_ref()) {
                            h.dispatch(h.ui.items[i].event().with(Input::Tree(key.clone(), None)));
                        }
                    });
                }
            });
            if node.children.is_empty() {
                container.append(&b);
            } else {
                let e = gtk::Expander::new(None);
                e.set_label_widget(Some(&b));
                let children = gtk::Box::new(gtk::Orientation::Vertical, 0);
                children.set_margin_start(16);
                rows(id, root, &children, &node.children, tree);
                e.set_child(Some(&children));
                e.set_expanded(tree.expanded.contains(&node.key));
                container.append(&e);
            }
        }
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let root = gtk::ScrolledWindow::builder().child(&content).build();
    rows(id, &root, &content, &tree.roots, tree);
    root.upcast()
}

// CSS providers are immutable after loading. Share the parsed rules within
// this window. An application generating unique colors cannot grow the
// lookup table without bound, and live widgets retain their own provider.
#[derive(Default)]
pub(super) struct Styles {
    pub(super) installed: HashMap<Widget, (std::rc::Rc<str>, gtk::CssProvider)>,
    parsed: HashMap<std::rc::Rc<str>, gtk::CssProvider>,
}

fn css(w: &impl IsA<Widget>, rules: String, styles: &mut Styles) {
    let w = w.as_ref();
    if styles
        .installed
        .get(w)
        .is_some_and(|(old, _)| old.as_ref() == rules)
    {
        return;
    }
    let ctx = w.style_context();
    if let Some((_, old)) = styles.installed.remove(w) {
        ctx.remove_provider(&old);
    }
    let (key, provider) = match styles.parsed.get_key_value(rules.as_str()) {
        Some((key, provider)) => (key.clone(), provider.clone()),
        None => {
            let provider = gtk::CssProvider::new();
            provider.load_from_data(&rules);
            let key = std::rc::Rc::<str>::from(rules);
            if styles.parsed.len() >= 128 {
                styles.parsed.clear();
            }
            styles.parsed.insert(key.clone(), provider.clone());
            (key, provider)
        }
    };
    ctx.add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    styles.installed.insert(w.clone(), (key, provider));
}

fn canvas_label(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Btn(Button::Plain | Button::Row) | Kind::Check(_) | Kind::Radio { .. }
    )
}

fn style(w: &Widget, ui: &Ui, i: usize, styles: &mut Styles) {
    use std::fmt::Write;
    let item = &ui.items[i];
    let mut base = String::from("min-height:0;min-width:0;padding:0;margin:0;transition:none;");
    // Labels without a native background sit directly on the app canvas.
    if canvas_label(&item.kind) && ui.painted(i).is_none() {
        write!(base, "color:#{:06x};", ui.theme.ink(Style::Body)).unwrap();
    }
    match item.kind {
        Kind::Text(s) | Kind::Icon(_, s) => base.push_str(&crate::fonts::css(s)),
        Kind::Box(fill, r) => {
            match fill {
                Fill::Gradient(g) => write!(base, "background-image:{};", g.css()).unwrap(),
                _ => write!(base, "background:#{:06x};", fill.rgb()).unwrap(),
            }
            write!(base, "border-radius:{r}px;").unwrap();
            if let Some(s) = ui.shadows.get(&i) {
                let [x, y] = s.offset;
                let [r, g, b] = [16, 8, 0].map(|n| (s.color >> n) & 255);
                write!(
                    base,
                    "box-shadow:{x}px {y}px {}px rgba({r},{g},{b},{});",
                    s.blur.max(0) / 2,
                    s.opacity.clamp(0., 1.)
                )
                .unwrap();
            }
        }
        Kind::Btn(b) => {
            for (class, active) in [
                (
                    "suggested-action",
                    matches!(b, Button::Primary | Button::Selected | Button::ActiveRow),
                ),
                ("destructive-action", matches!(b, Button::Danger)),
                ("flat", matches!(b, Button::Plain | Button::Row)),
            ] {
                if active {
                    w.add_css_class(class);
                } else {
                    w.remove_css_class(class);
                }
            }
        }
        _ => {}
    }
    let mut rules = format!("* {{{base}}}");
    if let Some(p) = ui.painted(i) {
        write!(
            rules,
            "* {{{}border-radius:{}px;padding:{}px {}px;}}",
            crate::fonts::css(p.font),
            p.radius,
            p.padding[1],
            p.padding[0]
        )
        .unwrap();
        for state in ["", ":hover", ":active", ":focus"] {
            let paint = p.at(Held {
                hovered: state == ":hover",
                pressed: state == ":active",
                focused: state == ":focus",
            });
            write!(rules, "*{state} {{color:#{:06x};", paint.ink).unwrap();
            if let Some(fill) = paint.fill {
                write!(rules, "background:#{fill:06x};").unwrap();
            }
            if let Some((ink, width)) = paint.border {
                write!(rules, "border:{width}px solid #{ink:06x};").unwrap();
            }
            rules.push('}');
        }
    }
    css(w, rules, styles);
}

impl Host {
    pub(super) fn accessibility(&self) {
        let (surfaces, regions) = crate::accessibility::plan(&self.ui);
        for info in surfaces {
            if let Some(w) = self.widgets.iter().find(|w| handle(*w) == info.handle) {
                let label = info
                    .description
                    .as_ref()
                    .map(|d| d.label.as_str())
                    .unwrap_or("");
                let value = info
                    .description
                    .as_ref()
                    .map(|d| d.value.as_str())
                    .unwrap_or("");
                w.update_property(&[
                    gtk::accessible::Property::Label(label),
                    gtk::accessible::Property::Description(value),
                ]);
            }
        }
        for live in regions.current.into_iter().filter(|r| r.speak) {
            speak(
                &self.window,
                &live.region.text,
                live.region.politeness == Politeness::Assertive,
            );
        }
    }
}

// GTK 4.14 introduced announcements. Resolve the symbol at runtime so the
// backend still runs on 4.6, where ATs can read the window description.
pub(crate) fn speak(w: &gtk::Window, text: &str, urgent: bool) {
    type Announce = unsafe extern "C" fn(Ptr, Str, i32);
    static ANNOUNCE: std::sync::OnceLock<Option<Announce>> = std::sync::OnceLock::new();
    let func = ANNOUNCE.get_or_init(|| {
        #[link(name = "dl")]
        unsafe extern "C" {
            fn dlsym(lib: Ptr, name: Str) -> Ptr;
        }
        // SAFETY: RTLD_DEFAULT searches GTK, already loaded for the live window.
        let ptr = unsafe { dlsym(null_mut(), c"gtk_accessible_announce".as_ptr()) };
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute::<Ptr, Announce>(ptr) })
        }
    });
    if let Some(f) = func
        && let Ok(s) = std::ffi::CString::new(text)
    {
        // SAFETY: GtkWindow implements GtkAccessible and GTK borrows the string for this call.
        unsafe {
            f(w.as_ptr().cast(), s.as_ptr(), if urgent { 2 } else { 1 });
        }
    } else {
        w.update_property(&[gtk::accessible::Property::Description(text)]);
    }
}
