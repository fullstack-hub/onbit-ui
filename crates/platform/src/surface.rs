//! Names, geometry and lifetime of the views that an application draws.
//!
//! Backends create and destroy the native views. The order of the notices is
//! decided here, so it is the same on every platform. Notices are collected
//! before they are delivered, because an application callback can reenter the
//! window procedure while it configures the view.
use crate::windows_state::Field;
use onbit_core::{Application, Item, Kind, NativeHandle, SurfaceAccessibility, SurfaceEvent, Ui};
use std::cell::RefCell;

struct Surface {
    name: String,
    handle: NativeHandle,
    size: (i32, i32),
    /// Key of the scroll area around it.
    area: Option<String>,
    /// Outside the visible part of its scroll area.
    scrolled_out: bool,
    announced: bool,
    reported: Option<(i32, i32, f64)>,
    visible: bool,
    /// Applied to this view.
    described: Option<SurfaceAccessibility>,
}

/// A surface whose accessible description changed.
pub(crate) struct Described {
    pub(crate) handle: NativeHandle,
    pub(crate) description: Option<SurfaceAccessibility>,
    /// The previous description had another value.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(crate) value_changed: bool,
}

type Notice = (String, NativeHandle, SurfaceEvent);

#[derive(Default)]
pub(crate) struct Registry {
    window: bool,
    closed: bool,
    surfaces: Vec<Surface>,
}

impl Registry {
    fn created(&mut self, name: &str, handle: NativeHandle) {
        // An item list assembled by hand can repeat a name. The first one counts.
        if !self.closed && self.surfaces.iter().all(|surface| surface.name != name) {
            self.surfaces.push(Surface {
                name: name.to_owned(),
                handle,
                size: (0, 0),
                area: None,
                scrolled_out: false,
                announced: false,
                reported: None,
                visible: false,
                described: None,
            });
        }
    }

    fn retain(&mut self, keep: impl Fn(&Surface) -> bool) -> Vec<Notice> {
        let mut notices = Vec::new();
        self.surfaces.retain(|surface| {
            let kept = keep(surface);
            if !kept && surface.announced {
                notices.push((surface.name.clone(), surface.handle, SurfaceEvent::Removed));
            }
            kept
        });
        notices
    }

    fn measure(&mut self, ui: &Ui) {
        for surface in &mut self.surfaces {
            let item = |it: &Item| name(it) == Some(&surface.name);
            if let Some(index) = ui.items.iter().position(item) {
                let (area, [_, _, width, height]) = ui.place(index);
                surface.size = (width, height);
                surface.area = area.map(str::to_owned);
                surface.scrolled_out = area.is_some() && ui.visible_rect(index).is_none();
            }
        }
    }

    fn describe(&mut self, ui: &Ui) -> Vec<Described> {
        let mut changes = Vec::new();
        for surface in &mut self.surfaces {
            let next = ui
                .surface_accessibility
                .iter()
                .find(|description| description.surface == surface.name);
            if surface.described.as_ref() != next {
                let value_changed = surface
                    .described
                    .as_ref()
                    .zip(next)
                    .is_some_and(|(old, new)| old.value != new.value);
                surface.described = next.cloned();
                changes.push(Described {
                    handle: surface.handle,
                    description: next.cloned(),
                    value_changed,
                });
            }
        }
        changes
    }

    fn update(&mut self, shown: bool, scale: f64) -> Vec<Notice> {
        let mut notices = Vec::new();
        for surface in &mut self.surfaces {
            let mut push = |event| notices.push((surface.name.clone(), surface.handle, event));
            if !std::mem::replace(&mut surface.announced, true) {
                push(SurfaceEvent::Created);
            }
            let (width, height) = surface.size;
            let present = width > 0 && height > 0;
            let next = Some((width, height, scale));
            if present && surface.reported != next {
                surface.reported = next;
                push(SurfaceEvent::Resized {
                    width,
                    height,
                    scale,
                });
            }
            let visible = shown && present && !surface.scrolled_out;
            if std::mem::replace(&mut surface.visible, visible) != visible {
                push(SurfaceEvent::Visible(visible));
            }
        }
        notices
    }
}

const REGISTRY: Field<RefCell<Registry>> = Field::new(|state| &state.surfaces);

fn change<T>(update: impl FnOnce(&mut Registry) -> T) -> T {
    REGISTRY.with(|registry| update(&mut registry.borrow_mut()))
}

fn deliver(model: &mut dyn Application, notices: Vec<Notice>) {
    for (name, handle, event) in notices {
        model.native_surface(&name, handle, event);
    }
}

pub(crate) fn name(item: &Item) -> Option<&str> {
    match &item.kind {
        Kind::NativeSurface(name) => Some(name),
        _ => None,
    }
}

/// Views with a surface or a scroll area are reconciled in place and never
/// parked in a cache.
pub(crate) fn contained(ui: &Ui) -> bool {
    !ui.scrolls.is_empty() || ui.items.iter().any(|item| name(item).is_some())
}

pub(crate) fn empty() -> bool {
    change(|registry| registry.surfaces.is_empty())
}

/// Before `window_ready`.
pub(crate) fn open(model: &mut dyn Application, window: NativeHandle) {
    change(|registry| registry.window = true);
    model.native_window(Some(window));
}

/// Before the backend destroys any view that `next` no longer names.
pub(crate) fn release(model: &mut dyn Application, next: &Ui) {
    if !empty() {
        let notices = change(|registry| {
            registry.retain(|surface| {
                // Another scroll area is another native parent.
                next.items.iter().enumerate().any(|(index, item)| {
                    name(item) == Some(&surface.name)
                        && next.place(index).0 == surface.area.as_deref()
                })
            })
        });
        deliver(model, notices);
    }
}

pub(crate) fn created(name: &str, handle: NativeHandle) {
    change(|registry| registry.created(name, handle));
}

/// After the view hierarchy matches `ui`.
pub(crate) fn sync(model: &mut dyn Application, ui: &Ui, shown: bool, scale: f64) {
    let notices = change(|registry| {
        registry.measure(ui);
        registry.update(shown, scale)
    });
    deliver(model, notices);
}

/// After the view hierarchy matches `ui`.
pub(crate) fn describe(ui: &Ui) -> Vec<Described> {
    change(|registry| registry.describe(ui))
}

/// After the window changed without a render.
pub(crate) fn refresh(model: &mut dyn Application, shown: bool, scale: f64) {
    let notices = change(|registry| registry.update(shown, scale));
    deliver(model, notices);
}

/// While every native object still exists. Later calls do nothing.
pub(crate) fn close(model: &mut dyn Application) {
    let (notices, window) = change(|registry| {
        registry.closed = true;
        (
            registry.retain(|_| false),
            std::mem::take(&mut registry.window),
        )
    });
    deliver(model, notices);
    if window {
        model.native_window(None);
    }
}

/// Shapes the Windows backend paints on the parent after the surface at
/// `index`. A child window hides its parent's output, so these areas are cut
/// out of it. A box has its corner radius.
#[cfg(any(windows, test))]
pub(crate) fn cutouts(ui: &Ui, index: usize) -> Vec<([i32; 4], Option<i32>)> {
    decorations(
        ui,
        ui.items[index].rect,
        index + 1,
        ui.scroll_of(index),
        &[],
    )
}

/// The same for the native parent of a scroll area. Its own shapes are drawn
/// inside it.
#[cfg(any(windows, test))]
pub(crate) fn cutouts_above_area(ui: &Ui, area: usize) -> Vec<([i32; 4], Option<i32>)> {
    let held = &ui.scrolls[area];
    let see_through: Vec<usize> = veils(ui, area).collect();
    decorations(ui, held.rect, held.items.end, None, &see_through)
}

/// Later drawing of the window that lets a scroll area show through, such as
/// the shade behind a dialog. A region cannot be partly open, so the area
/// draws these over its own content instead of being cut open for them.
#[cfg(any(windows, test))]
pub(crate) fn veils(ui: &Ui, area: usize) -> impl Iterator<Item = usize> + '_ {
    let area = &ui.scrolls[area];
    shades(ui, area.rect, area.items.end)
}

/// The see-through drawing of the window from `start` on that lies over `rect`.
#[cfg(any(windows, test))]
pub(crate) fn shades(
    ui: &Ui,
    [x, y, w, h]: [i32; 4],
    start: usize,
) -> impl Iterator<Item = usize> + '_ {
    (start..ui.items.len()).filter(move |&index| {
        let item = &ui.items[index];
        let clear = match item.kind {
            Kind::Box(onbit_core::Fill::Gradient(gradient), _) => !gradient.opaque(),
            Kind::Box(..) | Kind::Text(_) | Kind::Icon(..) | Kind::Image(_) => false,
            _ => return false,
        };
        let [a, b, c, d] = item.rect;
        (clear || ui.item_opacity(index) < 1.)
            && ui.scroll_of(index).is_none()
            && a < x + w
            && b < y + h
            && a + c > x
            && b + d > y
    })
}

#[cfg(any(windows, test))]
fn decorations(
    ui: &Ui,
    [x, y, w, h]: [i32; 4],
    start: usize,
    area: Option<usize>,
    except: &[usize],
) -> Vec<([i32; 4], Option<i32>)> {
    (start..ui.items.len())
        .filter(|&index| ui.scroll_of(index) == area && !except.contains(&index))
        .filter_map(|index| {
            let item = &ui.items[index];
            let radius = match item.kind {
                Kind::Box(_, radius) => Some(radius),
                Kind::Text(_) | Kind::Icon(..) | Kind::Image(_) => None,
                _ => return None,
            };
            let [a, b, c, d] = item.rect;
            (a < x + w && b < y + h && a + c > x && b + d > y && c > 0 && d > 0)
                .then_some((item.rect, radius))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::WINDOWS;
    use onbit_core::{Action, Button, Fill, Style, WindowEvent};
    use std::ptr::NonNull;

    #[derive(Default)]
    struct Model(Vec<String>);
    impl Application for Model {
        fn native_window(&mut self, window: Option<NativeHandle>) {
            self.0.push(format!("window {}", window.is_some()));
        }
        fn native_surface(&mut self, name: &str, handle: NativeHandle, event: SurfaceEvent) {
            // A callback can cause another notification for the same window.
            assert!(!empty() || event == SurfaceEvent::Removed);
            let NativeHandle::Gtk(handle) = handle else {
                panic!("unexpected handle")
            };
            self.0
                .push(format!("{name}@{} {event:?}", handle.as_ptr() as usize));
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            self.0.push(format!("{event:?}"));
            false
        }
        fn title(&self) -> &str {
            ""
        }
        fn size(&self) -> (i32, i32) {
            (800, 600)
        }
        fn render(&self) -> Ui {
            Ui::default()
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
    }
    impl Model {
        fn take(&mut self) -> Vec<String> {
            std::mem::take(&mut self.0)
        }
    }

    fn handle(address: usize) -> NativeHandle {
        NativeHandle::Gtk(NonNull::new(address as *mut _).unwrap())
    }

    fn view(surfaces: &[(&str, [i32; 4])]) -> Ui {
        let mut ui = Ui::default();
        for (name, rect) in surfaces {
            ui.native_surface(*rect, *name);
        }
        ui
    }

    #[test]
    fn a_kept_name_reports_only_changes_and_a_lost_name_is_removed() {
        let window = WINDOWS.with(|windows| windows.insert());
        let mut model = Model::default();
        open(&mut model, handle(1));
        let mut ui = view(&[("a", [0, 0, 640, 360]), ("b", [0, 0, 0, 0])]);
        release(&mut model, &ui);
        created("a", handle(16));
        created("b", handle(32));
        sync(&mut model, &ui, false, 1.);
        assert_eq!(
            model.take(),
            [
                "window true",
                "a@16 Created",
                "a@16 Resized { width: 640, height: 360, scale: 1.0 }",
                "b@32 Created",
            ]
        );

        refresh(&mut model, true, 1.);
        assert_eq!(model.take(), ["a@16 Visible(true)"]);
        // Moving neither recreates nor resizes the view.
        ui.items[0].rect = [80, 40, 640, 360];
        release(&mut model, &ui);
        sync(&mut model, &ui, true, 1.);
        assert!(model.take().is_empty());

        refresh(&mut model, true, 1.5);
        ui.items[1].rect = [0, 0, 20, 10];
        sync(&mut model, &ui, true, 1.5);
        assert_eq!(
            model.take(),
            [
                "a@16 Resized { width: 640, height: 360, scale: 1.5 }",
                "b@32 Resized { width: 20, height: 10, scale: 1.5 }",
                "b@32 Visible(true)",
            ]
        );

        ui.items[0].rect[3] = 0;
        sync(&mut model, &ui, true, 1.5);
        assert_eq!(model.take(), ["a@16 Visible(false)"]);

        ui.items.remove(0);
        release(&mut model, &ui);
        sync(&mut model, &ui, true, 1.5);
        assert_eq!(model.take(), ["a@16 Removed"]);

        // The name can return with a new view after its removal.
        let ui = view(&[("a", [0, 0, 8, 8]), ("b", [0, 0, 20, 10])]);
        release(&mut model, &ui);
        created("a", handle(48));
        sync(&mut model, &ui, true, 1.5);
        assert_eq!(model.take()[0], "a@48 Created");
        WINDOWS.with(|windows| windows.remove(window));
    }

    #[test]
    fn closing_releases_surfaces_then_the_window_once() {
        let window = WINDOWS.with(|windows| windows.insert());
        let mut model = Model::default();
        open(&mut model, handle(1));
        let ui = view(&[("a", [0, 0, 8, 8]), ("b", [8, 0, 8, 8])]);
        created("a", handle(16));
        created("b", handle(32));
        sync(&mut model, &ui, true, 2.);
        model.take();

        close(&mut model);
        model.window_event(WindowEvent::Closed);
        close(&mut model);
        assert_eq!(
            model.take(),
            ["a@16 Removed", "b@32 Removed", "window false", "Closed"]
        );
        // A late native callback cannot bring a surface back.
        created("a", handle(64));
        sync(&mut model, &ui, true, 2.);
        refresh(&mut model, false, 1.);
        release(&mut model, &Ui::default());
        assert!(model.take().is_empty());
        WINDOWS.with(|windows| windows.remove(window));
    }

    #[test]
    fn a_repeated_name_keeps_the_first_view() {
        let mut ui = view(&[("a", [0, 0, 8, 8])]);
        ui.items.extend(view(&[("a", [8, 0, 4, 4])]).items);
        let mut registry = Registry::default();
        registry.created("a", handle(16));
        registry.created("a", handle(32));
        registry.measure(&ui);
        assert_eq!(registry.surfaces.len(), 1);
        assert_eq!(registry.surfaces[0].handle, handle(16));
        assert_eq!(registry.surfaces[0].size, (8, 8));
    }

    #[test]
    fn a_surface_without_a_notice_leaves_silently() {
        let mut registry = Registry::default();
        registry.created("a", handle(16));
        assert!(registry.retain(|_| false).is_empty());
    }

    #[test]
    fn windows_keep_separate_surfaces_with_the_same_name() {
        WINDOWS.with(|windows| {
            let ids = [windows.insert(), windows.insert()];
            let mut models = [Model::default(), Model::default()];
            let ui = view(&[("a", [0, 0, 8, 8])]);
            for (i, id) in ids.into_iter().enumerate() {
                windows.scope(id, || {
                    created("a", handle(16 * (i + 1)));
                    sync(&mut models[i], &ui, true, 1.);
                });
                models[i].take();
            }
            windows.scope(ids[0], || close(&mut models[0]));
            windows.remove(ids[0]);
            assert_eq!(models[0].take(), ["a@16 Removed"]);
            windows.scope(ids[1], || refresh(&mut models[1], false, 1.));
            assert_eq!(models[1].take(), ["a@32 Visible(false)"]);
            windows.remove(ids[1]);
        });
    }

    #[test]
    fn scrolling_changes_visibility_and_another_area_replaces_the_view() {
        let window = WINDOWS.with(|windows| windows.insert());
        let mut model = Model::default();
        let scene = |key: &str| {
            let mut ui = Ui::default();
            let vertical = onbit_core::ScrollAxes::Vertical;
            ui.scroll_area([0, 0, 90, 100], key, vertical, [0, 400], |ui, _| {
                ui.native_surface([0, 150, 80, 60], "a");
            });
            ui
        };
        let mut ui = scene("one");
        created("a", handle(16));
        sync(&mut model, &ui, true, 1.);
        // The size is the whole surface, wherever it is clipped.
        let size = "a@16 Resized { width: 80, height: 60, scale: 1.0 }";
        assert_eq!(model.take(), ["a@16 Created", size]);
        ui.scrolls[0].offset = [0., 60.];
        sync(&mut model, &ui, true, 1.);
        assert_eq!(model.take(), ["a@16 Visible(true)"]);
        ui.scrolls[0].offset = [0., 210.];
        sync(&mut model, &ui, true, 1.);
        assert_eq!(model.take(), ["a@16 Visible(false)"]);
        release(&mut model, &scene("one"));
        assert!(model.take().is_empty());
        release(&mut model, &scene("two"));
        assert_eq!(model.take(), ["a@16 Removed"]);
        WINDOWS.with(|windows| windows.remove(window));
    }

    #[test]
    fn a_scroll_area_is_opened_only_for_later_shapes_of_the_window() {
        let mut ui = Ui::default();
        ui.panel([0, 0, 400, 300], Fill::Canvas, 0);
        let vertical = onbit_core::ScrollAxes::Vertical;
        ui.scroll_area([10, 10, 100, 100], "a", vertical, [0, 400], |ui, _| {
            ui.native_surface([10, 150, 80, 60], "video");
            ui.panel([20, 160, 20, 20], Fill::Card, 3);
        });
        ui.panel([50, 50, 100, 100], Fill::Card, 6);
        assert_eq!(cutouts_above_area(&ui, 0), [([50, 50, 100, 100], Some(6))]);
        assert_eq!(cutouts(&ui, 1), [([20, 160, 20, 20], Some(3))]);
    }

    #[test]
    fn only_later_parent_drawing_is_cut_out() {
        let mut ui = Ui::default();
        ui.panel([0, 0, 400, 300], Fill::Card, 0);
        ui.native_surface([10, 10, 200, 100], "a");
        ui.panel([20, 20, 80, 40], Fill::Card, 8);
        ui.text([24, 24, 60, 20], "Card", Style::Body);
        ui.button([24, 44, 60, 14], "Go", Action::none(), Button::Normal);
        ui.text([10, 110, 60, 20], "Below", Style::Body);
        ui.panel([200, 100, 80, 40], Fill::Card, 0);
        assert_eq!(
            cutouts(&ui, 1),
            [
                ([20, 20, 80, 40], Some(8)),
                ([24, 24, 60, 20], None),
                ([200, 100, 80, 40], Some(0)),
            ]
        );
    }
}
