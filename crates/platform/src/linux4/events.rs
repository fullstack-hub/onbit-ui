use super::*;
use crate::pointer::Event;
use glib::{Propagation, translate::from_glib_none};
use gtk::prelude::GtkWindowExt;
use std::{cell::Cell, rc::Rc};

pub(super) unsafe fn activate_window(ptr: Ptr) {
    let window: gtk::Window = unsafe { from_glib_none(ptr.cast::<gtk::ffi::GtkWindow>()) };
    activate(&window, window.is_mapped(), None, true);
}

pub(super) fn activate(
    window: &gtk::Window,
    mapped: bool,
    token: Option<&str>,
    keep_fullscreen: bool,
) {
    if let Some(token) = token {
        window.set_startup_id(token);
    } else {
        let display = gtk::prelude::WidgetExt::display(window);
        crate::gtk_shared::remap_for_activation(
            display.type_().name() == "GdkWaylandDisplay",
            mapped && !fullscreen::pending(),
            window.is_active(),
            || {
                let fullscreen = keep_fullscreen && window.is_fullscreen();
                if fullscreen {
                    let monitor = window
                        .surface()
                        .and_then(|s| display.monitor_at_surface(&s));
                    unsafe { fullscreen::begin(window.as_ptr().cast(), monitor) };
                }
                window.set_visible(false);
                if fullscreen {
                    window.unfullscreen();
                }
                // GTK 4 would replay the minimize request on the new surface.
                window.unminimize();
                window.set_visible(true);
            },
        );
    }
    window.present();
}

pub(super) unsafe fn resume_fullscreen(ptr: Ptr, monitor: Option<gdk::Monitor>) {
    let window: gtk::Window = unsafe { from_glib_none(ptr.cast::<gtk::ffi::GtkWindow>()) };
    if let Some(monitor) = monitor.filter(|m| m.is_valid()) {
        window.fullscreen_on_monitor(&monitor);
    } else {
        window.fullscreen();
    }
}

pub(super) fn leave_fullscreen(id: WindowId, window: &gtk::Window) {
    let cancelled = in_window(id, || fullscreen::cancel(window.as_ptr().cast()));
    let windowed = !window.is_fullscreen();
    window.unfullscreen();
    if cancelled == Some(true) && windowed {
        with(id, |h| {
            h.send(WindowEvent::ModeChanged(WindowMode::Windowed));
            h.resized(h.canvas.width(), h.canvas.height());
            h.render();
        });
    }
}

// Before GTK 4.8 scroll deltas are wheel steps, including fractional steps.
// Newer GTK also delivers logical pixels. Keep the runtime distinction
// without requiring the newer symbol when the binary loads on GTK 4.6.
fn wheel_units(controller: &gtk::EventControllerScroll) -> bool {
    type GetUnit =
        unsafe extern "C" fn(*mut gtk::ffi::GtkEventControllerScroll) -> gdk::ffi::GdkScrollUnit;
    static GET_UNIT: std::sync::OnceLock<Option<GetUnit>> = std::sync::OnceLock::new();
    let get_unit = GET_UNIT.get_or_init(|| {
        #[link(name = "dl")]
        unsafe extern "C" {
            fn dlsym(lib: Ptr, name: Str) -> Ptr;
        }
        // SAFETY: GTK is loaded for the lifetime of this controller and process.
        let symbol = unsafe { dlsym(null_mut(), c"gtk_event_controller_scroll_get_unit".as_ptr()) };
        if symbol.is_null() {
            None
        } else {
            // SAFETY: GetUnit matches the GTK 4.8 function's C signature.
            Some(unsafe { std::mem::transmute::<Ptr, GetUnit>(symbol) })
        }
    });
    // SAFETY: GTK borrows the live controller during its scroll signal.
    is_wheel(get_unit.map(|f| unsafe { f(controller.as_ptr()) }))
}

fn is_wheel(unit: Option<gdk::ffi::GdkScrollUnit>) -> bool {
    unit.unwrap_or(gdk::ffi::GDK_SCROLL_UNIT_WHEEL) == gdk::ffi::GDK_SCROLL_UNIT_WHEEL
}

#[test]
fn scroll_units_preserve_legacy_wheel_and_modern_pixel_deltas() {
    assert!(is_wheel(None));
    assert!(is_wheel(Some(gdk::ffi::GDK_SCROLL_UNIT_WHEEL)));
    assert!(!is_wheel(Some(gdk::ffi::GDK_SCROLL_UNIT_SURFACE)));
}

fn modifiers(s: gdk::ModifierType) -> Modifiers {
    use gdk::ModifierType as M;
    Modifiers {
        shift: s.contains(M::SHIFT_MASK),
        control: s.contains(M::CONTROL_MASK),
        alt: s.contains(M::ALT_MASK),
        meta: s.intersects(M::META_MASK | M::SUPER_MASK),
    }
}
impl Host {
    fn resized(&mut self, width: i32, height: i32) -> bool {
        if self.size == (width, height) || width <= 0 || height <= 0 || fullscreen::pending() {
            return false;
        }
        self.size = (width, height);
        self.send(WindowEvent::Resized {
            width,
            height,
            scale: self.window.scale_factor() as f64,
        });
        self.model.observes_window_events()
    }

    fn send(&mut self, event: WindowEvent) -> bool {
        self.model.observes_window_events() && self.model.window_event(event)
    }
    fn focused(&self) -> Option<usize> {
        let focus = GtkWindowExt::focus(&self.window)?;
        self.widgets
            .iter()
            .position(|w| *w == focus || focus.is_ancestor(w))
    }
    fn key(
        &mut self,
        key: gdk::Key,
        raw: u32,
        state: gdk::ModifierType,
        pressed: bool,
        repeat: bool,
    ) -> bool {
        let modifiers = modifiers(state);
        let code = crate::physical_key::evdev(raw.saturating_sub(8) as u16);
        let focused = self.focused();
        if let Some(i) = focused {
            let item = &self.ui.items[i];
            if pressed && self.ui.reports_field_events(&item.action) {
                let field = match key {
                    gdk::Key::Escape => Some(FieldKey::Escape),
                    gdk::Key::Return | gdk::Key::KP_Enter => Some(FieldKey::Enter),
                    gdk::Key::Up => Some(FieldKey::ArrowUp),
                    gdk::Key::Down => Some(FieldKey::ArrowDown),
                    gdk::Key::BackSpace if self.model.value(&item.action).is_empty() => {
                        Some(FieldKey::Backspace)
                    }
                    _ => None,
                };
                if let Some(key) = field
                    && self
                        .model
                        .field_key(&item.action, FieldKeyPress { key, modifiers })
                {
                    self.render();
                    return true;
                }
            }
            if !self.ui.takes_keyboard(i)
                && !crate::physical_key::observes_focused_button(&*self.model, &item.kind, code)
            {
                return false;
            }
        }
        if !self.model.observes_window_events() {
            return false;
        }
        let value = key.to_unicode().map(|c| c.to_string());
        self.model.key_value(value.as_deref());
        let consumed = self.send(WindowEvent::Key {
            code,
            pressed,
            repeat,
            modifiers,
        });
        self.model.key_value(None);
        if consumed {
            self.render();
        }
        consumed
    }

    pub(super) fn hide_tip(&mut self) {
        if let Some((popup, _)) = self.tip.take() {
            popup.set_visible(false);
            popup.unparent();
        }
    }
    fn tooltip(&mut self, x: i32, y: i32) {
        if self
            .tip
            .as_ref()
            .is_some_and(|(_, s)| Some(s.as_str()) == self.ui.tooltip_at(x, y))
        {
            return;
        }
        self.hide_tip();
        if let Some(text) = self.ui.tooltip_at(x, y) {
            let label = gtk::Label::builder()
                .label(text)
                .wrap(true)
                .max_width_chars(48)
                .build();
            let popup = gtk::Popover::builder()
                .child(&label)
                .autohide(false)
                .can_target(false)
                .build();
            popup.set_parent(&self.canvas);
            popup.set_pointing_to(Some(&gdk::Rectangle::new(x - 4, y - 6, 8, 12)));
            popup.add_css_class("tooltip");
            popup.set_visible(true);
            self.tip = Some((popup, text.to_owned()));
        }
    }
    // Pick through GtkScrolledWindow and the label inside a GtkButton.
    // Only the stable canvas gesture will be needed after the first press.
    fn press_button(&self, x: f64, y: f64) -> Option<gtk::Widget> {
        if self.ui.window_presses.is_empty() || !self.model.observes_window_events() {
            return None;
        }
        let hit = self.canvas.pick(x, y, gtk::PickFlags::DEFAULT)?;
        self.widgets.iter().enumerate().find_map(|(i, w)| {
            (self.ui.uses_window_press(i) && (hit == *w || hit.is_ancestor(w))).then(|| w.clone())
        })
    }

    fn point(
        &mut self,
        x: f64,
        y: f64,
        kind: PointerKind,
        state: gdk::ModifierType,
        clicks: u32,
        on_button: bool,
    ) -> bool {
        let modifiers = modifiers(state);
        let routed = self.window_press.route(kind, on_button);
        let (px, py) = (x.floor() as i32, y.floor() as i32);
        if kind == PointerKind::Move {
            let (shape, image) = self.ui.cursor_with_image_at(px, py).unwrap_or_default();
            if let Some(image) = image {
                let [x, y] = image.hotspot();
                let c = gdk::Cursor::from_texture(
                    &controls::texture(image.raster()),
                    x as i32,
                    y as i32,
                    None,
                );
                self.canvas.set_cursor(Some(&c));
            } else {
                self.canvas.set_cursor_from_name(cursor(shape));
            }
            if !state.intersects(
                gdk::ModifierType::BUTTON1_MASK
                    | gdk::ModifierType::BUTTON2_MASK
                    | gdk::ModifierType::BUTTON3_MASK,
            ) && !self.pointer.tracking()
            {
                self.tooltip(px, py);
            }
        } else {
            self.hide_tip();
        }
        if matches!(kind, PointerKind::Down(_)) {
            self.model.click_count(clicks);
            if !routed {
                self.pointer.pressing(modifiers, clicks);
            }
            if !routed && self.ui.focusable_surface_at(px, py).is_some() {
                GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
            }
        }
        if self.send(WindowEvent::Pointer {
            x,
            y,
            kind,
            modifiers,
        }) {
            self.render();
            return true;
        }
        if routed {
            return true;
        }
        let event = match kind {
            PointerKind::Down(0) => Event::Down,
            PointerKind::Up(0) => Event::Up,
            PointerKind::Move => Event::Move,
            PointerKind::Leave => Event::Leave,
            PointerKind::Scroll { dy, .. } => Event::Wheel(dy),
            _ => return false,
        };
        let result = self.pointer.update(&self.ui, event, px, py);
        if result.blur {
            GtkWindowExt::set_focus(&self.window, None::<&gtk::Widget>);
        }
        if let Some(action) = result.action {
            self.commit_fields();
            self.dispatch(action);
        }
        result.consume
    }
}

fn cursor(c: Cursor) -> Option<&'static str> {
    use Cursor::*;
    Some(match c {
        Default => return None,
        Pointer => "pointer",
        Text => "text",
        VerticalText => "vertical-text",
        Move => "move",
        Copy => "copy",
        Alias => "alias",
        ContextMenu => "context-menu",
        Help => "help",
        Wait => "wait",
        Progress => "progress",
        NoDrop => "no-drop",
        ResizeUp => "n-resize",
        ResizeDown => "s-resize",
        ResizeLeft => "w-resize",
        ResizeRight => "e-resize",
        ResizeHorizontal => "ew-resize",
        ResizeVertical => "ns-resize",
        ResizeNwse => "nwse-resize",
        ResizeNesw => "nesw-resize",
        Crosshair => "crosshair",
        Grab => "grab",
        Grabbing => "grabbing",
        NotAllowed => "not-allowed",
        Hidden => "none",
    })
}

fn pressed(button: u32) -> u8 {
    match button {
        1 => 0,
        2 => 1,
        3 => 2,
        n => n.saturating_sub(1) as u8,
    }
}
pub(super) fn install(
    id: WindowId,
    window: &gtk::Window,
    canvas: &gtk::Fixed,
    sizing: &gtk::DrawingArea,
    app: &dyn Application,
) -> gtk::IMMulticontext {
    window.connect_close_request(move |win| {
        let action = in_window(id, || {
            fullscreen::cancel(win.as_ptr().cast());
            content::close_requested()
        });
        match action {
            Some(content::Close::Defer) => {}
            Some(content::Close::Hide) => win.set_visible(false),
            _ if tray::can_hide(win.as_ptr().cast()) => win.set_visible(false),
            _ => {
                glib::idle_add_local_once(move || close(id));
            }
        }
        Propagation::Stop
    });
    let display = gtk::prelude::WidgetExt::display(window);
    let monitors = display.monitors();
    let x11 = display.type_().name() == "GdkX11Display";
    let signal = monitors.connect_items_changed(move |list, _, _, _| {
        in_window(id, || content::monitors(screens(list, x11)));
    });
    let watch = monitors.clone();
    let signal = RefCell::new(Some(signal));
    window.connect_destroy(move |_| {
        if let Some(handler) = signal.take() {
            watch.disconnect(handler);
        }
    });
    window.connect_map(move |_| {
        with(id, |h| {
            content::monitors(screens(&monitors, x11));
            h.frames.visibility(true);
            h.timers();
            surface::refresh(&mut *h.model, true, h.window.scale_factor() as f64);
            content::report_area(content::Area::new(true, None));
        });
    });
    window.connect_unmap(move |_| {
        with(id, |h| {
            h.caption = None;
            if crate::gtk_shared::remapping() {
                return;
            }
            fullscreen::cancel(h.window.as_ptr().cast());
            h.frames.visibility(false);
            h.timers();
            surface::refresh(&mut *h.model, false, h.window.scale_factor() as f64);
            content::report_area(content::Area::new(false, None));
        });
    });
    sizing.connect_resize(move |_, width, height| {
        if width > 0 && height > 0 && in_window(id, fullscreen::pending) != Some(true) {
            glib::idle_add_local_once(move || {
                with(id, |h| {
                    if h.resized(width, height) {
                        h.render();
                    }
                });
            });
        }
    });
    window.connect_maximized_notify(move |win| {
        in_window(id, || {
            if !fullscreen::pending() {
                content::maximized(win.is_maximized());
            }
        });
    });
    window.connect_fullscreened_notify(move |win| {
        with(id, |h| {
            if fullscreen::internal_mode(win.as_ptr().cast(), win.is_fullscreen()) {
                return;
            }
            fullscreen::remember(None);
            let mode = if win.is_fullscreen() {
                WindowMode::Fullscreen
            } else {
                WindowMode::Windowed
            };
            if h.send(WindowEvent::ModeChanged(mode)) {
                h.render();
            }
        });
    });
    window.connect_is_active_notify(move |win| {
        with(id, |h| {
            if win.is_fullscreen() && !win.is_active() && !fullscreen::pending() {
                let display = gtk::prelude::WidgetExt::display(win);
                if display.type_().name() == "GdkWaylandDisplay" {
                    fullscreen::remember(
                        win.surface().and_then(|s| display.monitor_at_surface(&s)),
                    );
                }
            }
            if h.send(WindowEvent::Focused(win.is_active())) {
                h.render();
            }
        });
    });
    window.connect_focus_widget_notify(move |_| {
        glib::idle_add_local_once(move || {
            with(id, |h| {
                let key = h
                    .focused()
                    .map(|i| h.ui.items[i].action.as_str())
                    .filter(|k| h.ui.reports_field_events(k));
                let changes = crate::field_events::moved(key);
                if !changes.is_empty() {
                    crate::field_events::report(&mut *h.model, &changes);
                    h.render();
                }
            });
        });
    });

    let im = gtk::IMMulticontext::new();
    im.set_client_widget(Some(canvas));
    im.connect_commit(move |_, text| {
        with(id, |h| {
            if !h.ui.raw_keyboard && h.send(WindowEvent::ImeCommit(text.to_owned())) {
                h.render();
            }
        });
    });
    im.connect_preedit_changed(move |im| {
        let (text, _, caret) = im.preedit_string();
        with(id, |h| {
            if h.ui.raw_keyboard {
                return;
            }
            if !text.is_empty() {
                let byte = text
                    .char_indices()
                    .nth(caret.max(0) as usize)
                    .map_or(text.len(), |(i, _)| i);
                h.model.ime_selection(byte..byte);
            }
            if h.send(WindowEvent::ImePreedit(text.to_string())) {
                h.render();
            }
        });
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let held = Rc::new(RefCell::new(std::collections::HashSet::new()));
    let reset = held.clone();
    let focus = im.clone();
    window.connect_is_active_notify(move |w| {
        if w.is_active() {
            focus.focus_in();
        } else {
            reset.borrow_mut().clear();
            focus.focus_out();
        }
    });
    let down = held.clone();
    let input = im.clone();
    keys.connect_key_pressed(move |controller, k, raw, state| {
        let repeat = !down.borrow_mut().insert(raw);
        let mods = modifiers(state);
        if !mods.meta
            && let Some(shortcut) = shortcut(controller, raw, k, mods)
            && let Some(cmd) = with(id, |h| {
                crate::menu::accelerator(&h.menus, shortcut).cloned()
            })
            .flatten()
        {
            menus::command(id, cmd);
            return Propagation::Stop;
        }
        if with(id, |h| h.key(k, raw, state, true, repeat)).unwrap_or(false) {
            return Propagation::Stop;
        }
        filter(id, controller, &input).into()
    });
    let input = im.clone();
    keys.connect_key_released(move |controller, k, raw, state| {
        held.borrow_mut().remove(&raw);
        if !with(id, |h| h.key(k, raw, state, false, false)).unwrap_or(false) {
            filter(id, controller, &input);
        }
    });
    window.add_controller(keys);
    let clicks = gtk::GestureClick::new();
    clicks.set_propagation_phase(gtk::PropagationPhase::Capture);
    clicks.set_button(0);
    clicks.connect_pressed(move |g, n, x, y| {
        let consumed = with(id, |h| {
            let hit = (g.current_button() == 1)
                .then(|| h.press_button(x, y))
                .flatten();
            if let Some(button) = &hit {
                // Claim before the event handler can replace the child.
                g.set_state(gtk::EventSequenceState::Claimed);
                if button.gets_focus_on_click() {
                    button.grab_focus();
                }
            } else if g.current_button() == 1 && h.ui.drags_window(x as i32, y as i32) {
                if n == 2 {
                    if h.window.is_maximized() {
                        h.window.unmaximize();
                    } else {
                        h.window.maximize();
                    }
                } else if let Some(t) = h.window.surface().and_downcast::<gdk::Toplevel>()
                    && let Some(device) = g.current_event_device()
                {
                    t.begin_move(&device, 1, x, y, g.current_event_time());
                }
                return true;
            }
            h.point(
                x,
                y,
                PointerKind::Down(pressed(g.current_button())),
                g.current_event_state(),
                n as u32,
                hit.is_some(),
            )
        })
        .unwrap_or(false);
        if consumed {
            g.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    clicks.connect_released(move |g, n, x, y| {
        if with(id, |h| {
            h.point(
                x,
                y,
                PointerKind::Up(pressed(g.current_button())),
                g.current_event_state(),
                n as u32,
                false,
            )
        })
        .unwrap_or(false)
        {
            g.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    clicks.connect_cancel(move |_, _| {
        with(id, |h| {
            if h.window_press.cancel() && h.send(WindowEvent::CancelInput) {
                h.render();
            }
        });
    });
    canvas.add_controller(clicks);
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    let pos = Rc::new(Cell::new((0., 0.)));
    let at = pos.clone();
    motion.connect_motion(move |g, x, y| {
        at.set((x, y));
        with(id, |h| {
            h.point(x, y, PointerKind::Move, g.current_event_state(), 0, false)
        });
    });
    motion.connect_leave(move |g| {
        with(id, |h| {
            h.point(
                -1.,
                -1.,
                PointerKind::Leave,
                g.current_event_state(),
                0,
                false,
            )
        });
    });
    canvas.add_controller(motion);
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
    scroll.connect_scroll(move |g, dx, dy| {
        let (x, y) = pos.get();
        with(id, |h| {
            h.point(
                x,
                y,
                PointerKind::Scroll {
                    dx,
                    dy,
                    lines: wheel_units(g),
                },
                g.current_event_state(),
                0,
                false,
            )
        })
        .unwrap_or(false)
        .into()
    });
    canvas.add_controller(scroll);
    if app.accepts_file_drops() {
        drops(id, canvas);
    }
    im
}

fn filter(id: WindowId, controller: &gtk::EventControllerKey, input: &gtk::IMMulticontext) -> bool {
    // Native editors have their own input methods. Only filter window-level keys here.
    with(id, |h| {
        h.model.observes_window_events() && !h.ui.raw_keyboard && h.focused().is_none()
    })
    .unwrap_or(false)
        && controller
            .current_event()
            .is_some_and(|event| input.filter_keypress(&event))
}

fn shortcut(
    controller: &gtk::EventControllerKey,
    raw: u32,
    k: gdk::Key,
    mods: Modifiers,
) -> Option<Shortcut> {
    let key = if let Some(n) = k
        .name()?
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
    {
        ShortcutKey::Function(n)
    } else {
        if !mods.control {
            return None;
        }
        let key = controller
            .widget()?
            .display()
            .map_keycode(raw)?
            .into_iter()
            .find(|(entry, _)| entry.level() == 0 && entry.group() == 0)?
            .1;
        ShortcutKey::Character(key.to_unicode()?.to_ascii_lowercase())
    };
    Some(Shortcut {
        key,
        primary: mods.control,
        shift: mods.shift,
        alt: mods.alt,
    })
}

fn drops(id: WindowId, canvas: &gtk::Fixed) {
    let dest = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    dest.set_preload(true);
    dest.connect_enter(move |d, x, y| {
        let paths = d
            .value()
            .and_then(|v| v.get::<gdk::FileList>().ok())
            .map(|l| l.files().iter().filter_map(|f| f.path()).collect())
            .unwrap_or_default();
        with(id, |h| {
            let reply = crate::drag::enter(&mut *h.model, (x, y), paths);
            if reply.delivered {
                h.render();
            }
        });
        gdk::DragAction::COPY
    });
    dest.connect_motion(move |_, x, y| {
        with(id, |h| {
            let reply = crate::drag::motion(&mut *h.model, (x, y));
            if reply.delivered {
                h.render();
            }
        });
        gdk::DragAction::COPY
    });
    dest.connect_leave(move |_| {
        with(id, |h| {
            if crate::drag::leave(&mut *h.model).delivered {
                h.render();
            }
        });
    });
    dest.connect_drop(move |_, value, x, y| {
        let Ok(files) = value.get::<gdk::FileList>() else {
            return false;
        };
        with(id, |h| {
            let mut r = crate::drag::drop(&mut *h.model, (x, y));
            if !r.delivered {
                crate::drag::enter(
                    &mut *h.model,
                    (x, y),
                    files.files().iter().filter_map(|f| f.path()).collect(),
                );
                r = crate::drag::drop(&mut *h.model, (x, y));
            }
            if r.delivered {
                h.render();
            }
            r.accepted
        })
        .unwrap_or(false)
    });
    canvas.add_controller(dest);
}

fn screens(list: &gio::ListModel, x11: bool) -> Vec<Monitor> {
    list.iter::<gdk::Monitor>()
        .flatten()
        .enumerate()
        .map(|(i, m)| {
            let r = m.geometry();
            let scale = m.scale_factor().max(1);
            let logical = [r.x(), r.y(), r.width(), r.height()];
            let bounds = if x11 {
                content::Area::x11(logical, scale)
            } else {
                logical
            };
            // GDK 4 has no cross-compositor work-area or primary-monitor API.
            Monitor {
                id: i as i64,
                bounds,
                work_area: bounds,
                scale: scale as f32,
                primary: i == 0,
            }
        })
        .collect()
}

#[cfg(test)]
#[test]
#[ignore = "requires a graphical GTK 4 session"]
fn window_press_uses_the_scrolled_button_then_lives_on_the_canvas() {
    struct Tiles(Rc<RefCell<Vec<PointerKind>>>);
    impl Application for Tiles {
        fn title(&self) -> &str {
            "Tiles"
        }
        fn size(&self) -> (i32, i32) {
            (320, 200)
        }
        fn observes_window_events(&self) -> bool {
            true
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {
            panic!("no button activation")
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if let WindowEvent::Pointer { kind, .. } = event {
                self.0.borrow_mut().push(kind);
            }
            false
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            if self.0.borrow().is_empty() {
                ui.scroll_area(
                    [10, 10, 220, 110],
                    "tiles",
                    ScrollAxes::Vertical,
                    [220, 500],
                    |ui, _| {
                        ui.button(
                            [20, 20, 140, 64],
                            "",
                            Action::message(()).id("tile"),
                            Button::Normal,
                        );
                        ui.window_press("tile");
                    },
                );
            }
            ui
        }
    }
    gtk::init().unwrap();
    let events = Rc::new(RefCell::new(vec![]));
    let id = open(
        Box::new(Tiles(events.clone())),
        &glib::MainLoop::new(None, false),
        None,
    );
    let context = glib::MainContext::default();
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(2) {
        context.iteration(false);
        if with(id, |h| h.press_button(48., 48.).is_some()) == Some(true) {
            break;
        }
    }
    with(id, |h| {
        let state = gdk::ModifierType::empty();
        let hit = h.press_button(48., 48.);
        assert_eq!(hit.as_ref(), h.widgets.first());
        assert!(hit.is_some());
        assert!(h.point(48., 48., PointerKind::Down(0), state, 1, true));
        h.render();
        assert!(h.widgets.is_empty());
        assert!(h.point(52., 47., PointerKind::Move, state, 0, false));
        assert!(h.point(58., 46., PointerKind::Up(0), state, 1, false));
    })
    .unwrap();
    assert_eq!(
        *events.borrow(),
        [PointerKind::Down(0), PointerKind::Move, PointerKind::Up(0)]
    );
    close(id);
}
