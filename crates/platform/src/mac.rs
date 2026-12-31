//! AppKit objects live on the main thread. The window owns its current view hierarchy.
//! Delegate callbacks borrow the model only for the duration of one action.
#![allow(unsafe_op_in_unsafe_fn)]
use self::menu::standard_menu;
use crate::fonts::font;
use crate::{
    surface,
    windows_state::{Field, WindowId, Windows},
};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, ClassBuilder, Sel};
use objc2::runtime::{AnyObject as Obj, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use onbit_core::*;
use std::{cell::RefCell, ptr::null_mut};

mod accent;
mod accessibility;
mod bars;
mod button_title;
mod calendar;
mod chrome;
mod controls;
mod cues;
mod cursor;
mod dropping;
mod editing;
mod events;
mod field_events;
mod focus;
mod frames;
mod fullscreen;
mod images;
mod items;
mod labels;
mod limits;
mod looks;
mod menu;
mod mixed;
mod panels;
mod pointer;
mod quit;
mod rows;
mod screen_gaps;
mod scroll;
mod states;
mod static_text;
mod tabbing;
mod tooltips;
mod tray;
mod tree;
mod typing;

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}
type Id = *mut Obj;
// Cached roots are owned by the window's container, not by the raw pointers.
// At most two inactive scenes survive. Reconcile on every activation so
// reusing the native hierarchy never makes it the application state.
struct Scene {
    key: String,
    root: Id,
    ui: Ui,
    views: Vec<Id>,
}
struct Host {
    clock: crate::playback::Clock,
    appearance_key: Option<String>,
    alternate: Option<Scene>,
    #[cfg(feature = "diagnostics")]
    reference: bool,
    #[cfg(feature = "diagnostics")]
    force_window_theme: bool,
    buttons: appearance::Buttons,
    detached: controls::Detached,
    shared: shared::Shared,
    scene: Option<String>,
    root: Id,
    container: Id,
    cache: Vec<Scene>,
    app: Box<dyn Application>,
    ui: Ui,
    window: Id,
    target: Id,
    fields: Vec<(String, Id, bool)>,
    scale: f64,
    views: Vec<Id>,           // unowned, held by window.contentView
    areas: Vec<scroll::Area>, // as views, in the order of ui.scrolls
    scroll: crate::scroll::Tracker,
    full: bool,
    scheduled: bool,
    generation: usize,
    created: usize,
    /// The indeterminate bars that are animating.
    busy: Vec<Retained<Obj>>,
}
#[derive(Default)]
pub(crate) struct WindowState {
    host: RefCell<Option<Host>>,
    input: RefCell<Option<events::Input>>,
    pointer: RefCell<crate::pointer::Pointer>,
    pub(crate) observer: RefCell<Option<crate::content::Observer>>,
    pub(crate) surfaces: RefCell<crate::surface::Registry>,
    pub(crate) announced: RefCell<crate::accessibility::Tracker>,
    pub(crate) drag: RefCell<crate::drag::Tracker>,
    pub(crate) dialog: RefCell<crate::dialog::Slot>,
    pub(crate) wake: crate::wake::WakeQueue,
    frames: RefCell<frames::Frames>,
    transition: RefCell<fullscreen::Transition>,
    native_window: RefCell<Option<Retained<Obj>>>,
    pub(crate) frame: crate::frame::Frame,
    pub(crate) focus: crate::focus::Pending,
    pub(crate) field_focus: crate::field_events::Focused,
    pub(crate) raw_keyboard: std::cell::Cell<bool>,
    key_loop_pending: std::cell::Cell<bool>,
    pub(crate) limits: crate::limits::Stored,
}

thread_local! {
    pub(crate) static WINDOWS: Windows = Windows::default();
}
const HOST: Field<RefCell<Option<Host>>> = Field::new(|state| &state.host);

fn in_window<T>(id: WindowId, f: impl FnOnce() -> T) -> Option<T> {
    WINDOWS.with(|windows| windows.scope(id, f))
}

fn in_native<T>(window: Id, f: impl FnOnce() -> T) -> Option<T> {
    WINDOWS.with(|windows| windows.scope(windows.id_for_native(window as usize)?, f))
}

const NATIVE_WINDOW: Field<RefCell<Option<Retained<Obj>>>> =
    Field::new(|state| &state.native_window);

define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[ivars = WindowId]
    struct Target;
    impl Target {
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _application: &Obj, urls: &Obj) {
            self.in_window(|| unsafe { events::queue_urls(urls) });
        }
        #[unsafe(method(controlTextDidChange:))]
        fn field_changed(&self, notification: &Obj) {
            self.in_window(|| unsafe { typing::changed(msg_send![notification, object]) });
        }
        #[unsafe(method(textDidChange:))]
        fn text_area_changed(&self, notification: &Obj) {
            self.in_window(|| unsafe { typing::changed(msg_send![notification, object]) });
        }
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn field_command(&self, control: &Obj, _editor: &Obj, command: objc2::runtime::Sel) -> bool {
            let control = std::ptr::from_ref(control).cast_mut();
            self.in_window(|| unsafe {
                field_events::command(control) || tabbing::command(control, command)
            }) == Some(true)
        }
        #[unsafe(method(textView:doCommandBySelector:))]
        fn area_command(&self, view: &Obj, _command: objc2::runtime::Sel) -> bool {
            let view = std::ptr::from_ref(view).cast_mut();
            self.in_window(|| unsafe { field_events::command(view) }) == Some(true)
        }
        #[unsafe(method(activate:))]
        fn activate(&self, sender: &Obj) {
            self.in_window(|| {
                HOST.with(|h| {
                    let Ok(mut borrow) = h.try_borrow_mut() else {
                        return;
                    };
                    let Some(host) = borrow.as_mut() else { return };
                    unsafe {
                        let tag: isize = msg_send![sender, tag];
                        let Some(item) = host.ui.items.get(tag as usize) else {
                            return;
                        };
                        if host.views.get(tag as usize).copied()
                            != Some(std::ptr::from_ref(sender).cast_mut())
                        {
                            return;
                        }
                        // Removing the sender must not free it while AppKit is dispatching.
                        let pinned: Id = msg_send![sender, retain];
                        let _: Id = msg_send![pinned, autorelease];
                        let event = item.event();
                        if let Kind::Calendar(previous) = item.kind {
                            let Some(date) = calendar::value(std::ptr::from_ref(sender).cast_mut())
                            else {
                                return;
                            };
                            if date == previous {
                                return;
                            }
                            host.app.edit(&item.action, date.to_string());
                        }
                        host.commit_fields();
                        if matches!(host.ui.items[tag as usize].kind, Kind::Range(_)) {
                            let value: i32 = msg_send![sender, intValue];
                            host.app
                                .edit(&host.ui.items[tag as usize].action, value.to_string());
                        }
                        host.dispatch_action(&event);
                    }
                });
            });
        }
        #[unsafe(method(outlineView:viewForTableColumn:item:))]
        fn tree_cell(&self, outline: &Obj, _column: &Obj, item: &Obj) -> Id {
            unsafe { tree::cell(outline, item) }
        }
        #[unsafe(method(outlineViewSelectionDidChange:))]
        fn tree_selection(&self, notification: &Obj) {
            self.in_window(|| {
                unsafe { tree::selection(notification) };
            });
        }
        #[unsafe(method(themeIdle:))]
        fn theme_idle(&self, _sender: &Obj) {
            self.in_window(|| {
                HOST.with(|slot| {
                    if let Ok(mut b) = slot.try_borrow_mut()
                        && let Some(h) = b.as_mut()
                    {
                        autoreleasepool(|_| unsafe {
                            h.theme_idle();
                        });
                    }
                });
            });
        }
        #[unsafe(method(prepareButtons:))]
        fn prepare_buttons(&self, _sender: &Obj) {
            self.in_window(|| {
                HOST.with(|slot| {
                    if let Ok(mut b) = slot.try_borrow_mut()
                        && let Some(h) = b.as_mut()
                    {
                        autoreleasepool(|_| unsafe {
                            h.prepare_buttons();
                        });
                    }
                });
            });
        }
        #[unsafe(method(animationStep:))]
        fn step(&self, _sender: &Obj) {
            self.in_window(|| {
                HOST.with(|s| {
                    if let Ok(mut b) = s.try_borrow_mut()
                        && let Some(h) = b.as_mut()
                    {
                        h.scheduled = false;
                        let animate = h.app.animating();
                        if animate {
                            unsafe {
                                h.commit_fields();
                            }
                            h.app.tick();
                        }
                        if h.clock.advance(&h.ui, &mut *h.app) || animate {
                            unsafe {
                                h.render();
                            }
                        } else if h.clock.active() {
                            unsafe {
                                h.schedule_step();
                            }
                        }
                    }
                });
            });
        }
        #[unsafe(method(windowDidResignKey:))]
        fn resign_key(&self, _note: &Obj) {
            self.in_window(|| {
                pointer::cancel();
                unsafe {
                    pointer::release_cursor();
                    events::focus(false);
                }
                looks::activation(false);
                chrome::resigned();
            });
        }
        #[unsafe(method(windowDidBecomeKey:))]
        fn become_key(&self, _note: &Obj) {
            self.in_window(|| {
                unsafe {
                    events::focus(true);
                }
                looks::activation(true);
                fullscreen::schedule_pending();
            });
        }
        #[unsafe(method(windowDidMove:))]
        fn did_move(&self, note: &Obj) {
            self.in_window(|| unsafe {
                events::area(msg_send![note, object]);
            });
        }
        #[unsafe(method(windowDidMiniaturize:))]
        fn miniaturized(&self, note: &Obj) {
            self.in_window(|| unsafe {
                events::area(msg_send![note, object]);
            });
        }
        #[unsafe(method(windowDidDeminiaturize:))]
        fn restored(&self, note: &Obj) {
            self.in_window(|| unsafe {
                events::area(msg_send![note, object]);
            });
        }
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn visibility_changed(&self, note: &Obj) {
            self.in_window(|| unsafe {
                events::area(msg_send![note, object]);
            });
        }
        #[unsafe(method(applicationDidResignActive:))]
        fn app_inactive(&self, _note: &Obj) {
            chrome::pressed(false);
        }
        #[unsafe(method(applicationDidHide:))]
        fn app_hidden(&self, _note: &Obj) {
            for_windows(|| unsafe {
                events::visibility();
            });
        }
        #[unsafe(method(applicationDidUnhide:))]
        fn app_visible(&self, _note: &Obj) {
            for_windows(|| unsafe {
                events::visibility();
            });
        }
        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn screens_changed(&self, _note: &Obj) {
            let monitors = unsafe { events::monitors() };
            for_windows(|| unsafe {
                crate::content::monitors(monitors.clone());
                events::visibility();
            });
        }
        #[unsafe(method(windowWillResize:toSize:))]
        fn will_resize(&self, window: &Obj, proposed: NSSize) -> NSSize {
            self.in_window(|| unsafe { limits::resize(window, proposed) }).unwrap_or(proposed)
        }
        #[unsafe(method(windowWillUseStandardFrame:defaultFrame:))]
        fn standard_frame(&self, window: &Obj, default_frame: NSRect) -> NSRect {
            self.in_window(|| unsafe { limits::standard_frame(window, default_frame) })
                .unwrap_or(default_frame)
        }
        #[unsafe(method(windowDidResize:))]
        fn resize(&self, note: &Obj) {
            self.in_window(|| unsafe {
                events::geometry(msg_send![note, object]);
            });
        }
        #[unsafe(method(windowDidChangeBackingProperties:))]
        fn backing_changed(&self, note: &Obj) {
            self.in_window(|| unsafe {
                events::geometry(msg_send![note, object]);
            });
        }
        #[unsafe(method(windowWillEnterFullScreen:))]
        fn will_enter_fullscreen(&self, _note: &Obj) {
            self.in_window(|| {
                fullscreen::begin();
            });
        }
        #[unsafe(method(windowWillExitFullScreen:))]
        fn will_exit_fullscreen(&self, _note: &Obj) {
            self.in_window(|| {
                fullscreen::begin();
            });
        }
        #[unsafe(method(windowDidEnterFullScreen:))]
        fn did_enter_fullscreen(&self, _note: &Obj) {
            self.in_window(|| {
                fullscreen::finish(Some(WindowMode::Fullscreen));
            });
        }
        #[unsafe(method(windowDidExitFullScreen:))]
        fn did_exit_fullscreen(&self, _note: &Obj) {
            self.in_window(|| {
                fullscreen::finish(Some(WindowMode::Windowed));
            });
        }
        #[unsafe(method(windowDidFailToEnterFullScreen:))]
        fn did_fail_to_enter_fullscreen(&self, _window: &Obj) {
            self.in_window(|| {
                fullscreen::finish(None);
            });
        }
        #[unsafe(method(windowDidFailToExitFullScreen:))]
        fn did_fail_to_exit_fullscreen(&self, _window: &Obj) {
            self.in_window(|| {
                fullscreen::finish(None);
            });
        }
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, window: &Obj) -> bool {
            self.in_window(|| unsafe {
                let root = WINDOWS.with(|windows| windows.root() == Some(*self.ivars()));
                use crate::content::Close;
                match crate::content::close_requested() {
                    Close::Defer => return false,
                    Close::Default if !(root && tray::available()) => return true,
                    _ => {}
                }
                let _: () = msg_send![window,orderOut:self];
                events::visibility();
                close_owned(*self.ivars());
                false
            })
            .unwrap_or(true)
        }
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _app: &Obj, visible: bool) -> bool {
            self.in_window(|| {
                let handled = HOST.with(|slot| {
                    slot.try_borrow_mut()
                        .ok()
                        .and_then(|mut host| host.as_mut().map(|host| host.app.reopen()))
                        .unwrap_or(false)
                });
                if handled {
                    return false;
                }
                if tray::installed() && !visible {
                    unsafe { tray::reopen() };
                    return false;
                }
                true
            })
            .unwrap_or(true)
        }
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _app: &Obj) -> usize {
            quit::requested(self, || {
                self.in_window(|| {
                    HOST.with(|slot| {
                        let mut host = slot.try_borrow_mut().ok()?;
                        host.as_mut()?.app.defer_quit()
                    })
                })
                .flatten()
            })
        }
        #[unsafe(method(onbitQuitLimit:))]
        fn quit_limit(&self, _: Option<&Obj>) {
            unsafe { quit::end() };
        }
        #[unsafe(method(applicationWillTerminate:))]
        fn terminate(&self, _notification: &Obj) {
            self.in_window(|| {
                unsafe { tray::remove() };
                events::stop();
            });
            close_children();
        }
        #[unsafe(method(menuNeedsUpdate:))]
        fn update_tray(&self, menu: &Obj) {
            self.in_window(|| {
                unsafe { tray::update(menu, self) };
            });
        }
        #[unsafe(method(onbitTrayCommand:))]
        fn tray_command(&self, sender: &Obj) {
            self.in_window(|| {
                unsafe { tray::activate(sender) };
            });
        }
        #[unsafe(method(windowWillClose:))]
        fn close(&self, note: &Obj) {
            let id = *self.ivars();
            let root = WINDOWS.with(|windows| windows.root() == Some(id));
            self.in_window(events::stop);
            close_owned(id);
            if root {
                unsafe {
                    let app: Id = msg_send![class!(NSApplication), sharedApplication];
                    quit::root_closed(app, self);
                }
            } else {
                // AppKit is still executing close on the window and calling its delegate.
                unsafe {
                    let window: Id = msg_send![note, object];
                    let pinned: Id = msg_send![window, retain];
                    let _: Id = msg_send![pinned, autorelease];
                }
                WINDOWS.with(|windows| windows.remove(id));
            }
        }
    }
);
impl Target {
    fn new(id: WindowId) -> Retained<Self> {
        let mtm = MainThreadMarker::new().expect("AppKit main thread");
        let this = Self::alloc(mtm).set_ivars(id);
        unsafe { msg_send![super(this), init] }
    }

    fn in_window<T>(&self, f: impl FnOnce() -> T) -> Option<T> {
        in_window(*self.ivars(), f)
    }
}

fn for_windows(mut f: impl FnMut()) {
    WINDOWS.with(|windows| {
        for id in windows.ids() {
            windows.scope(id, &mut f);
        }
    });
}

fn close_children() {
    WINDOWS.with(|windows| {
        for child in windows
            .ids()
            .into_iter()
            .filter(|&id| Some(id) != windows.root())
        {
            dispose_window(child);
        }
    });
}

/// Popups close with the window that opened them.
fn close_owned(id: WindowId) {
    for popup in WINDOWS.with(|windows| windows.owned(id)) {
        dispose_window(popup);
    }
}

fn dispose_window(id: WindowId) {
    close_owned(id);
    in_window(id, || unsafe {
        events::stop();
        if let Some(window) = NATIVE_WINDOW.with(|slot| slot.borrow().clone()) {
            let _: () = msg_send![&*window,setDelegate:null_mut::<Obj>()];
            let _: () = msg_send![&*window, close];
        }
    });
    WINDOWS.with(|windows| windows.remove(id));
}

fn ns(t: &str) -> Retained<NSString> {
    NSString::from_str(t)
}
fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
unsafe fn color(rgb: u32) -> Id {
    let component = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
    msg_send![class!(NSColor),colorWithSRGBRed:component(16),green:component(8),blue:component(0),alpha:1.0_f64]
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateWithRoundedRect(
        rect: NSRect,
        rx: f64,
        ry: f64,
        transform: *const std::ffi::c_void,
    ) -> *const std::ffi::c_void;
    fn CGPathCreateCopyByStrokingPath(
        path: *const std::ffi::c_void,
        transform: *const std::ffi::c_void,
        width: f64,
        cap: i32,
        join: i32,
        miter: f64,
    ) -> *const std::ffi::c_void;
    fn CGPathRelease(path: *const std::ffi::c_void);
}

/// A shadow fills its path, even under a box that is see-through while it is
/// off. Cast it from a band along the edge only. The caller releases the path.
unsafe fn edge_band(glyph: NSRect, radius: f64) -> *const std::ffi::c_void {
    let shape = CGPathCreateWithRoundedRect(glyph, radius, radius, std::ptr::null());
    let band = CGPathCreateCopyByStrokingPath(shape, std::ptr::null(), 1., 0, 0, 10.);
    CGPathRelease(shape);
    band
}

// The layer's default shadow follows every opaque pixel, including the title.
// Use the native cell's indicator geometry, which also respects layout direction.
unsafe fn indicator_edge(view: Id, radio: bool, ink: Id) {
    let layer: Id = msg_send![view, layer];
    let _: () = msg_send![layer,setShadowOpacity:0_f32];
    let Some(glyph) = accent::glyph(view, radio) else {
        return;
    };
    let side = glyph.size.width;
    let radius = if radio { side / 2.0 } else { side * 0.27 };
    let path = edge_band(glyph, radius);
    if !path.is_null() {
        let cg: *const std::ffi::c_void = msg_send![ink, CGColor];
        let _: () = msg_send![layer,setShadowPath:path];
        CGPathRelease(path);
        let _: () = msg_send![layer,setShadowColor:cg];
        let _: () = msg_send![layer,setShadowOffset:NSSize::new(0.,0.)];
        let _: () = msg_send![layer,setShadowRadius:0.75_f64];
        let _: () = msg_send![layer,setShadowOpacity:0.65_f32];
    }
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

// A new view hosts a gradient layer, which AppKit keeps at the view's size.
unsafe fn paint_gradient(v: Id, gradient: Gradient, radius: i32) {
    let layer: Id = msg_send![class!(CAGradientLayer), layer];
    let colors: Id = msg_send![class!(NSMutableArray), array];
    let locations: Id = msg_send![class!(NSMutableArray), array];
    let mut stops = gradient.stops().to_vec();
    // Core Animation needs two stops.
    if stops.len() == 1 {
        stops.push(stops[0]);
    }
    for stop in stops {
        let component = |shift: u32| ((stop.rgb() >> shift) & 255) as f64 / 255.;
        let color: Id = msg_send![class!(NSColor),colorWithSRGBRed:component(16),green:component(8),blue:component(0),alpha:stop.alpha()];
        let cg: *const std::ffi::c_void = msg_send![color, CGColor];
        let _: () = msg_send![colors,addObject:cg.cast::<Obj>().cast_mut()];
        let location: Id = msg_send![class!(NSNumber),numberWithDouble:stop.position()];
        let _: () = msg_send![locations,addObject:location];
    }
    let bounds: NSRect = msg_send![v, bounds];
    let [start, end] = gradient.unit_line(bounds.size.width, bounds.size.height);
    let _: () = msg_send![layer,setColors:colors];
    let _: () = msg_send![layer,setLocations:locations];
    // The layer's unit square has its origin at the bottom left.
    let _: () = msg_send![layer,setStartPoint:NSPoint::new(start[0], 1. - start[1])];
    let _: () = msg_send![layer,setEndPoint:NSPoint::new(end[0], 1. - end[1])];
    let _: () = msg_send![layer,setCornerRadius:radius as f64];
    let _: () = msg_send![layer,setMasksToBounds:true];
    let _: () = msg_send![v,setLayer:layer];
    let _: () = msg_send![v,setWantsLayer:true];
}

unsafe fn paint(v: Id, fill: Fill, radius: i32) {
    if let Fill::Gradient(gradient) = fill {
        return paint_gradient(v, gradient, radius);
    }
    let _: () = msg_send![v,setWantsLayer:true];
    let layer: Id = msg_send![v, layer];
    let cg: *const std::ffi::c_void = msg_send![color(fill.rgb()), CGColor];
    let _: () = msg_send![layer,setBackgroundColor:cg];
    let _: () = msg_send![layer,setCornerRadius:radius as f64];
}
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSForegroundColorAttributeName: *const NSString;
    static NSAppearanceNameAccessibilityHighContrastAqua: *const NSString;
    static NSAppearanceNameAccessibilityHighContrastDarkAqua: *const NSString;
    static NSFontAttributeName: *const NSString;
}

// Retained rows need a new tint on appearance changes but keep their title and cell.
unsafe fn row_tint(view: Id, theme: onbit_core::Theme) {
    let ink = color(theme.ink(Style::Body));
    let _: () = msg_send![view,setContentTintColor:ink];
}
unsafe fn paint_selection(owner: Id, ui: &Ui, button: Button) {
    let background = ui.theme.button_colors(button).map_or_else(
        || ui.theme.fill(Fill::Selected),
        |(background, _)| background,
    );
    paint(owner, Fill::Rgb(background), 7);
}

unsafe fn button_appearance(v: Id, ui: &Ui, button: Button, text: &str) {
    let custom = ui.theme.button_colors(button);
    let selected = matches!(button, Button::Selected | Button::ActiveRow);
    if button == Button::Primary {
        let background = custom.map_or(ui.theme.fill(Fill::Blue), |(background, _)| background);
        // An inactive AppKit bezel can turn gray while its attributed title stays white.
        // Keep the native NSButton hit target and draw the resolved pair together.
        if custom.is_some() {
            let _: () = msg_send![v,setBordered:false];
            paint(v, Fill::Rgb(background), 8);
        } else {
            let _: () = msg_send![v,setBordered:true];
            let _: () = msg_send![v,setBezelColor:color(background)];
        }
    } else if button == Button::Danger {
        // AppKit chooses the foreground for both active and inactive windows.
        let _: () = msg_send![v,setHasDestructiveAction:true];
        let _: () = msg_send![v,setBezelColor:color(ui.theme.fill(Fill::Error))];
        return;
    } else if selected {
        let owner = if button == Button::ActiveRow {
            rows::background(v)
        } else {
            v
        };
        paint_selection(owner, ui, button);
    } else if matches!(button, Button::Row | Button::Plain) {
        let owner = if button == Button::Row {
            rows::background(v)
        } else {
            v
        };
        let layer: Id = msg_send![owner, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer,setBackgroundColor:std::ptr::null::<std::ffi::c_void>()];
        }
    } else {
        return;
    }

    let row_title;
    let title = if !text.is_empty() && matches!(button, Button::Row | Button::ActiveRow) {
        row_title = format!("  {text}");
        ns(&row_title)
    } else {
        ns(text)
    };
    if let Some((_, foreground)) = custom {
        let values = [color(foreground), font(Style::Body)];
        let keys = [NSForegroundColorAttributeName, NSFontAttributeName];
        let attributes: Id = msg_send![class!(NSDictionary),dictionaryWithObjects:values.as_ptr(),forKeys:keys.as_ptr(),count:values.len()];
        let alloc: Id = msg_send![class!(NSAttributedString), alloc];
        let attributed: Id = msg_send![alloc,initWithString:&*title,attributes:attributes];
        let _: () = msg_send![v,setContentTintColor:null_mut::<Obj>()];
        let _: () = msg_send![v,setAttributedTitle:attributed];
        let _: () = msg_send![attributed, release];
    } else {
        let tint = if selected {
            color(ui.theme.ink(Style::OnSelected))
        } else if matches!(button, Button::Row | Button::Plain) {
            row_tint(v, ui.theme);
            let _: () = msg_send![v,setTitle:&*title];
            return;
        } else {
            null_mut()
        };
        let _: () = msg_send![v,setContentTintColor:tint];
        let _: () = msg_send![v,setTitle:&*title];
    }
}

unsafe fn make(cls: &objc2::runtime::AnyClass, rect: NSRect) -> Id {
    let alloc: Id = msg_send![cls, alloc];
    let view: Id = msg_send![alloc,initWithFrame:rect];
    msg_send![view, autorelease]
}

/// Image views accept dragged files unless told otherwise, also when they are
/// not editable. The window is the destination.
unsafe fn make_icon(cls: &objc2::runtime::AnyClass, rect: NSRect) -> Id {
    let view = make(cls, rect);
    let _: () = msg_send![view, unregisterDraggedTypes];
    view
}

fn handle(object: Id) -> std::ptr::NonNull<std::ffi::c_void> {
    std::ptr::NonNull::new(object.cast()).expect("AppKit object")
}

unsafe fn place_surface(view: Id, [x, y, w, h]: [i32; 4], height: i32) {
    let wanted = frame(
        x as f64,
        (height - y - h) as f64,
        w.max(0) as f64,
        h.max(0) as f64,
    );
    let current: NSRect = msg_send![view, frame];
    if current != wanted {
        let _: () = msg_send![view,setFrame:wanted];
    }
    let _: () = msg_send![view,setHidden:w <= 0 || h <= 0];
}

/// Whether surfaces can be seen, and physical pixels per logical unit.
unsafe fn surface_state(window: Id, scale: f64) -> (bool, f64) {
    let backing: f64 = msg_send![window, backingScaleFactor];
    (events::shown(window), backing * scale)
}

// A label or glyph may be layered over a native row button. Let that button
// handle the click, including when the pointer is directly over the text.
extern "C" fn pass_through(_: *mut Obj, _: Sel, _: NSPoint) -> Id {
    null_mut()
}
// Some symbol names were introduced after the first macOS release with SF Symbols.
unsafe fn set_symbol(view: Id, symbol: &str) {
    let image = items::symbol_image(symbol).or_else(|| items::symbol_image("questionmark.circle"));
    let _: () = msg_send![view,setImage:image.as_deref()];
}

unsafe fn update_symbol(view: Id, prev: &Item, item: &Item, ui: &Ui) {
    let (Kind::Icon(before, prior), Kind::Icon(after, style)) = (&prev.kind, &item.kind) else {
        return;
    };
    // Vector templates are rasterized at the destination size. Moving a
    // view or changing its tint alone keeps the installed image.
    if (before != after || prev.rect[2..] != item.rect[2..])
        && let Some(icon) = ui.vector_icon(after)
    {
        let [_, _, w, h] = item.rect;
        items::vector_icon(view, icon, NSSize::new(w.into(), h.into()));
    } else if before != after {
        set_symbol(view, after);
    }
    if prior.rgb() != style.rgb() {
        let _: () = msg_send![view,setContentTintColor:color(style.rgb())];
    }
}

unsafe fn platform_symbol(name: &str) -> Id {
    let alternatives: &[&str] = match name {
        "calculator" => &["plus.forwardslash.minus", "plusminus.circle", "function"],
        "arrow.trianglehead.clockwise" => &["arrow.clockwise"],
        "arrow.left.arrow.right" => &["arrow.left.arrow.right.circle", "arrow.right.arrow.left"],
        "arrow.up.right.square" => &["arrow.up.right"],
        "bolt.horizontal.fill" => &["bolt.fill"],
        "clock.arrow.circlepath" => &["clock"],
        "cursorarrow" => &["cursorarrow.click", "arrow.up.left"],
        "externaldrive.connected.to.line.below" => &["externaldrive"],
        "folder.badge.minus" => &["folder"],
        "icloud.and.arrow.down" => &["icloud"],
        "lock.shield" => &["lock"],
        "macmini" => &["desktopcomputer"],
        "person.badge.shield.checkmark" => {
            &["person.crop.circle.badge.checkmark", "person.crop.circle"]
        }
        "photo.on.rectangle" => &["photo"],
        "server.rack" => &["externaldrive"],
        "sparkles" => &["star"],
        "square.stack.3d.up.fill" => &["square.stack.fill", "square.stack"],
        "tablecells" => &["tablecells.badge.ellipsis", "rectangle.grid.2x2"],
        "terminal.fill" => &["terminal"],
        "text.magnifyingglass" => &["magnifyingglass"],
        "waveform.path" => &["waveform"],
        _ => &[],
    };
    let preferred = match name {
        "icloud" => Some("folder.badge.icloud"),
        "desktopcomputer" => Some("macpro.gen3"),
        _ => None,
    };
    for candidate in preferred
        .into_iter()
        .chain([name])
        .chain(alternatives.iter().copied())
    {
        let image: Id = msg_send![class!(NSImage),imageWithSystemSymbolName:&*ns(candidate),accessibilityDescription:null_mut::<Obj>()];
        if !image.is_null() {
            return image;
        }
    }
    null_mut()
}

#[cfg(test)]
thread_local! {
    static ICON_DRAWN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static BUTTON_DRAWN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
// A pass-through caption or image has no cell hover or rollover state.
// NSControl recalculates its interactive bounds on every scroll. Keep
// NSView's own tracking (including tooltips and app-installed areas).
extern "C" fn passive_tracking(view: Id, _: Sel) {
    unsafe {
        let _: () = msg_send![super(view, class!(NSView)), updateTrackingAreas];
    }
}

// These views let hits through and have no interactive cell content.
// Preserve NSView cursor rectangles without asking the cell for a cursor
// for every visible control when the clip view moves.
extern "C" fn passive_cursor(view: Id, _: Sel) {
    unsafe {
        let _: () = msg_send![super(view, class!(NSView)), resetCursorRects];
    }
}

fn decoration(icon: bool) -> &'static AnyClass {
    use std::sync::OnceLock;
    static ICON: OnceLock<&AnyClass> = OnceLock::new();
    static LABEL: OnceLock<&AnyClass> = OnceLock::new();
    let (slot, name, base) = if icon {
        (&ICON, c"OnbitIcon", class!(NSImageView))
    } else {
        (&LABEL, c"OnbitLabel", class!(NSTextField))
    };
    slot.get_or_init(|| {
        let mut builder = ClassBuilder::new(name, base).unwrap();
        #[cfg(test)]
        if icon {
            extern "C" fn draw(view: Id, _: Sel, rect: NSRect) {
                ICON_DRAWN.set(ICON_DRAWN.get() + 1);
                unsafe {
                    let _: () = msg_send![super(view,class!(NSImageView)),drawRect:rect];
                }
            }
            unsafe {
                builder.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
            }
        }
        unsafe {
            if icon {
                builder.add_method(
                    sel!(resetCursorRects),
                    passive_cursor as extern "C" fn(Id, Sel),
                );
                builder.add_method(
                    sel!(updateTrackingAreas),
                    passive_tracking as extern "C" fn(Id, Sel),
                );
            }
            builder.add_method(
                sel!(hitTest:),
                pass_through as extern "C" fn(*mut Obj, Sel, NSPoint) -> Id,
            );
        }
        builder.register()
    })
}

/// A panel lets a click through to the control under it, as on Windows and
/// Linux, unless it was asked to block.
fn panel_class(blocks: bool) -> &'static AnyClass {
    static DRAWN: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    if blocks {
        return class!(NSView);
    }
    DRAWN.get_or_init(|| {
        let mut builder = ClassBuilder::new(c"OnbitPanel", class!(NSView)).unwrap();
        unsafe {
            builder.add_method(
                sel!(hitTest:),
                pass_through as extern "C" fn(*mut Obj, Sel, NSPoint) -> Id,
            );
        }
        builder.register()
    })
}

// AppKit normally draws a square mask around an unbordered button's title.
// Keep the keyboard focus mask on the rounded picker row instead.
extern "C" fn picker_mask_bounds(view: Id, _: Sel) -> NSRect {
    unsafe { msg_send![view, bounds] }
}
extern "C" fn picker_mask(view: Id, _: Sel) {
    unsafe {
        let bounds: NSRect = msg_send![view, bounds];
        let shape: Id = msg_send![class!(NSBezierPath),bezierPathWithRoundedRect:bounds,xRadius:7.0_f64,yRadius:7.0_f64];
        let _: () = msg_send![shape, fill];
    }
}
fn picker_class() -> &'static AnyClass {
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut builder = ClassBuilder::new(c"OnbitPickerButton", class!(NSButton)).unwrap();
        builder.add_class_method(
            sel!(cellClass),
            controls::borderless_cell as extern "C" fn(_, _) -> _,
        );
        builder.add_method(
            sel!(focusRingMaskBounds),
            picker_mask_bounds as extern "C" fn(Id, Sel) -> NSRect,
        );
        builder.add_method(
            sel!(drawFocusRingMask),
            picker_mask as extern "C" fn(Id, Sel),
        );
        builder.add_method(
            sel!(resetCursorRects),
            rows::reset_cursor as extern "C" fn(Id, Sel),
        );
        builder.add_method(
            sel!(updateTrackingAreas),
            rows::update_tracking as extern "C" fn(Id, Sel),
        );
        builder.register()
    })
}
// AppKit paints the field editor's focus halo outside its frame. Keep the
// shared layout and hit targets, reserving the extra space on the editor side.
fn editor_width(ui: &Ui, field: &str, width: i32) -> i32 {
    let combo = ui.gestures.iter().any(|gesture| {
        matches!(
            gesture, Gesture::Choice{editor:Some(key),..} if key==field
        )
    });
    if combo { (width - 5).max(1) } else { width }
}

#[test]
fn combo_editor_leaves_clearance_for_the_appkit_focus_ring() {
    for width in [240, 340] {
        let mut ui = Ui::default();
        ui.combobox(
            [0, 0, width, 38],
            "query",
            "frequency",
            &[("one", "Daily")],
            "",
            false,
        );
        let item = &ui.items[0];
        let end = editor_width(&ui, &item.action, item.rect[2]);
        assert_eq!(width - 84 - end, 9);
        assert_eq!(editor_width(&ui, "other", width), width);
    }
}

/// The frame of a model rectangle in a parent of this height, whose origin
/// AppKit has at the bottom.
fn appkit_frame([x, y, w, h]: [i32; 4], height: i32) -> NSRect {
    frame(x.into(), (height - y - h).into(), w.into(), h.into())
}

fn picker_open(ui: &Ui, item: &Item) -> Option<bool> {
    ui.gestures.iter().find_map(|g| match g {
        Gesture::Choice { trigger, open, .. } if *trigger == item.action => Some(*open),
        _ => None,
    })
}

unsafe fn picker_accessibility(view: Id, part: forms::PickerPart) {
    use forms::PickerPart;
    let (role, help) = (
        ns(match part {
            PickerPart::Trigger(_) => "AXPopUpButton",
            PickerPart::Option(_) => "AXMenuItem",
        }),
        ns(part.description()),
    );
    let cell: Id = msg_send![view, cell];
    for element in [view, cell] {
        let _: () = msg_send![element,setAccessibilityRole:&*role];
        match part {
            PickerPart::Trigger(open) => {
                let _: () = msg_send![element,setAccessibilityExpanded:open];
            }
            PickerPart::Option(selected) => {
                let _: () = msg_send![element,setAccessibilitySelected:selected];
            }
        }
        let _: () = msg_send![element,setAccessibilityHelp:&*help];
    }
}

fn fit_label(r: &mut NSRect, text: &str, s: Style) -> f64 {
    let lines = text.lines().count().max(1) as f64;
    let text_h = if s.custom_font().is_some() {
        crate::fonts::text_height(text, s)
    } else {
        (s.font().0 + 5) as f64 * lines
    }
    .min(r.size.height);
    r.origin.y += ((r.size.height - text_h) / 2.).floor();
    r.size.height = text_h;
    lines
}

unsafe fn make_button(
    ui: &Ui,
    i: usize,
    r: NSRect,
    title: &Retained<NSString>,
    full: bool,
    target: Id,
) -> Id {
    let it = &ui.items[i];
    let Kind::Btn(b) = it.kind else {
        unreachable!()
    };
    let trigger = picker_open(ui, it);
    let look = ui.looks.contains_key(&i);
    let picker = trigger.is_some()
        || ui
            .gestures
            .iter()
            .any(|g| matches!(g, Gesture::Choice { options, .. } if options.contains(&it.action)));
    // Borderless buttons share the same rounded focus geometry, including
    // sidebar rows, segmented options, calendar cells and icon actions.
    let rounded = picker || !matches!(b, Button::Normal | Button::Primary | Button::Danger);
    #[cfg(feature = "diagnostics")]
    let init = crate::timing::stage("button_init");
    let view: Id = if look {
        let button = make(looks::button_class(), r);
        let _: () = msg_send![button,setTitle:&**title];
        let _: () = msg_send![button,setTarget:target];
        let _: () = msg_send![button,setAction:sel!(activate:)];
        button
    } else if full && !rounded {
        msg_send![class!(NSButton),buttonWithTitle:&**title,target:target,action:sel!(activate:)]
    } else {
        // Our frame is already known. Avoid the factory's sizeToFit pass.
        let button = make(
            if rounded {
                picker_class()
            } else {
                controls::push_class()
            },
            r,
        );
        if rounded {
            // A list's background button has no title to draw outside its
            // bounds. Keep the native press and exterior focus ring.
            if it.handler.get::<onbit_core::RowAction>().is_some() {
                let _: () = msg_send![button,setClipsToBounds:true];
            }
            // The open trigger already has the theme-colored outline. Keep
            // the native exterior ring for keyboard navigation and on return.
            let ring_type = if trigger == Some(true) {
                1_usize
            } else {
                2_usize
            };
            let _: () = msg_send![button,setFocusRingType:ring_type];
        }
        // Primary and borderless titles are set with their tint below.
        if matches!(b, Button::Normal | Button::Danger) {
            let _: () = msg_send![button,setTitle:&**title];
        }
        let _: () = msg_send![button,setTarget:target];
        let _: () = msg_send![button,setAction:sel!(activate:)];
        button
    };
    #[cfg(feature = "diagnostics")]
    drop(init);
    #[cfg(feature = "diagnostics")]
    let style = crate::timing::stage("button_style");
    // An alternate AppKit initializer may not have used the text cell defaults.
    let face = font(Style::Body);
    let current: Id = msg_send![view, font];
    if current != face {
        let _: () = msg_send![view,setFont:face];
    }
    if look {
        // `looks::sync` sets the rest.
        let _: () = msg_send![view,setBordered:false];
    } else if matches!(b, Button::Normal | Button::Primary | Button::Danger) {
        // Choice gestures can also give a bordered action the rounded mask.
        if rounded {
            let _: () = msg_send![view,setBordered:true];
        }
        let bezel: usize = msg_send![view, bezelStyle];
        if bezel != 1 {
            let _: () = msg_send![view,setBezelStyle:1_usize];
        }
    } else {
        let bordered: bool = msg_send![view, isBordered];
        if bordered {
            let _: () = msg_send![view,setBordered:false];
        }
        if matches!(b, Button::Row | Button::ActiveRow) {
            let _: () = msg_send![view,setAlignment:0_isize];
        }
    }
    if look {
    } else if trigger.is_some() {
        button_appearance(view, ui, b, &format!("  {}", it.text));
    } else {
        button_appearance(view, ui, b, &it.text);
    }
    let cell: Id = msg_send![view, cell];
    let line_break: usize = msg_send![cell, lineBreakMode];
    if line_break != 4 {
        let _: () = msg_send![cell,setLineBreakMode:4_isize];
    }
    #[cfg(feature = "diagnostics")]
    drop(style);
    #[cfg(feature = "diagnostics")]
    let _accessibility = crate::timing::stage("button_ax");
    if let Some(part) = ui.picker_part(i) {
        picker_accessibility(view, part);
    }
    if rows::list_button(it) {
        rows::rebind(view, ui, i);
        return view;
    }
    let name = ui.accessible_name(i);
    // VoiceOver prefers the native button title over AXDescription.
    // Keep the displayed title short while exposing the full action.
    let override_name = (name != it.text).then(|| ns(name));
    let spoken = override_name.as_deref().unwrap_or(title);
    let _: () = msg_send![view,setAccessibilityLabel:spoken];
    // Ordinary cells already expose their title. Only override an indirect
    // name or a picker title with leading layout padding.
    if override_name.is_some() || picker {
        let _: () = msg_send![view,setAccessibilityTitle:spoken];
        let _: () = msg_send![cell,setAccessibilityTitle:spoken];
    }
    view
}

mod appearance;
mod shared;
impl Host {
    unsafe fn dispatch_action(&mut self, event: &Action) {
        #[cfg(feature = "diagnostics")]
        crate::timing::dispatch();
        self.clock.1.input(&self.ui, event.key());
        let trigger = self.ui.choice_trigger(event.key());
        self.app.dispatch(event);
        self.render();
        if let Some(i) = trigger.and_then(|id| self.ui.choice_focus(&id)) {
            let _: bool = msg_send![self.window,makeFirstResponder:self.views[i]];
        }
        #[cfg(feature = "diagnostics")]
        crate::timing::updated();
    }

    unsafe fn commit_fields(&mut self) {
        for (key, field, multiline) in &self.fields {
            if *multiline {
                let composing: bool = msg_send![editing::editor(*field), hasMarkedText];
                if composing {
                    continue;
                }
                let value = editing::text(*field);
                if value != self.app.value(key) {
                    self.app.edit(key, value);
                }
                continue;
            }
            // The shared field editor can still own the latest text when Return fires.
            let editor: Id = msg_send![*field, currentEditor];
            // A pointer event or a timer can arrive between two IME keystrokes.
            // Only expose finalized text to the application's edit handler.
            if !editor.is_null() && msg_send![editor, hasMarkedText] {
                continue;
            }
            let value: *const NSString = if editor.is_null() {
                msg_send![*field, stringValue]
            } else {
                msg_send![editor, string]
            };
            // Empty fields are common in a toolbar. Avoid crossing the
            // NSString UTF-8 bridge for each one on every button press.
            if self.app.value(key).is_empty() && (*value).length() == 0 {
                continue;
            }
            let text = (*value).to_string();
            if text != self.app.value(key) {
                self.app.edit(key, text);
            }
        }
    }

    unsafe fn schedule_step(&mut self) {
        if !self.scheduled && frames::can_step(self.window) {
            self.scheduled = true;
            let delay = if self.clock.1.active() {
                0.016_f64
            } else {
                0.1_f64
            };
            let _: () = msg_send![self.target,performSelector:sel!(animationStep:),withObject:self.target,afterDelay:delay];
        }
    }
    unsafe fn render(&mut self) {
        #[cfg(feature = "diagnostics")]
        let _render = list_measure::span("render");
        // Scroll feedback can require several view passes for one delivery.
        self.generation += 1;
        self.render_view();
        // Rows for a new position belong to the same frame.
        for _ in 0..crate::scroll::SETTLE {
            if !self.scroll.report(&mut *self.app, &self.ui) {
                break;
            }
            self.render_view();
        }
        self.restore_closed();
        frames::sync(self);
        items::animate_progress(self);
        cursor::apply(self.window, self.root, &self.ui, self.app.size());
        looks::hover(self, true);
        chrome::sync_title(self);
        chrome::sync_blend(self);
        if crate::limits::read(&*self.app) {
            limits::schedule();
        }
        if crate::focus::collect(&mut *self.app) {
            focus::schedule();
        }
        if crate::field_events::rendered(&self.ui) {
            field_events::schedule();
        }
        if self.ui.raw_keyboard != crate::raw_keyboard::applied() {
            events::schedule_raw_keyboard();
        }
        if crate::frame::popup().is_some_and(|popup| popup.transparent) {
            // The shadow follows the painted pixels.
            let _: () = msg_send![self.window, invalidateShadow];
        }
        if crate::dialog::take(&mut *self.app) {
            panels::schedule_open(WINDOWS.with(Windows::current));
        }
    }

    /// A list closed because its place moved. Its choices are gone, and the
    /// window has the keyboard if one of them had it.
    unsafe fn restore_closed(&mut self) {
        if let Some(trigger) = self.scroll.take_closed(&self.ui)
            && self.root_has_keyboard()
            && let Some(&view) = self.views.get(trigger)
        {
            let _: bool = msg_send![self.window,makeFirstResponder:view];
        }
    }
    unsafe fn root_has_keyboard(&self) -> bool {
        let focus: Id = msg_send![self.window, firstResponder];
        focus.is_null() || focus == self.window
    }

    unsafe fn render_view(&mut self) {
        let (w, h) = self.app.size();
        if self.app.observes_window_events() {
            self.scale = 1.0;
            if !self.container.is_null() {
                let size = NSSize::new(w as f64, h as f64);
                let bounds: NSRect = msg_send![self.container, bounds];
                if bounds.size != size {
                    let _: () = msg_send![self.container,setBoundsSize:size];
                }
            }
            self.fit_root();
        }
        #[cfg(feature = "diagnostics")]
        let layout_start = crate::timing::layout_start();
        #[cfg(feature = "diagnostics")]
        if let Some(steps) = &mut self.scroll.verification {
            steps.push(crate::scroll::VerificationStep::Render);
        }
        let mut ui = self
            .app
            .render()
            .settled(&self.ui, (w, h), &crate::fonts::label_width);
        #[cfg(feature = "diagnostics")]
        crate::timing::layout_end(layout_start, ui.items.len());
        #[cfg(any(feature = "svg", feature = "png"))]
        crate::content::resolve_images(&mut ui, || surface_state(self.window, self.scale).1);
        let native = surface::contained(&ui);
        let areas = !ui.scrolls.is_empty();
        if self.full || self.container.is_null() {
            surface::release(&mut *self.app, &Ui::default());
        } else {
            surface::release(&mut *self.app, &ui);
        }
        let next = self.app.scene_key().filter(|_| !native).map(str::to_owned);
        let reduced = !ui.slides.is_empty() && frames::reduced_motion();
        self.clock.1.paint(&self.ui, &mut ui, reduced);
        self.clock.sync(&self.ui, &ui);
        if self.clock.active() || self.app.animating() {
            self.schedule_step();
        }
        let mut switching = next != self.scene;
        let key = self.app.appearance_cache_key().filter(|_| {
            !self.full
                && !native
                && next.is_none()
                && !ui
                    .items
                    .iter()
                    .any(|it| matches!(it.kind, Kind::Field(true) | Kind::TextArea))
        });
        #[cfg(feature = "diagnostics")]
        let key = key.filter(|_| !self.reference);
        let shared = self.app.share_theme_decorations()
            && self.app.system_window_appearance()
            && !self.full
            && !areas
            && !switching
            && key.is_none()
            && next.is_none();
        // Window-wide appearance changes affect both subtrees. They cannot
        // use a cache whose entries inherit different content appearances.
        #[cfg(feature = "diagnostics")]
        let shared = shared && !self.force_window_theme;
        let prepare = !shared
            && self.app.prepare_theme_buttons()
            && !areas
            && !self.full
            && key.is_none()
            && next.is_none()
            && !ui
                .items
                .iter()
                .any(|i| matches!(i.kind, Kind::Field(true) | Kind::TextArea));
        let same = key.is_some() && key == self.appearance_key.as_deref();
        if !same && let Some(old) = self.alternate.take() {
            let _: () = msg_send![old.root, removeFromSuperview];
        }
        self.appearance_key = key.map(str::to_owned);
        if self.shared_transition(&ui, shared) {
            return;
        }
        let theme_change = prepare && !switching && !self.root.is_null() && ui.dark != self.ui.dark;
        self.sync_buttons(&ui, prepare && !switching);
        // Pin each layer-backed hierarchy to its own native appearance.
        // Keep editing and keyboard focus in place, including marked text.
        if same && !switching && ui.dark != self.ui.dark {
            let responder: Id = msg_send![self.window, firstResponder];
            if responder.is_null() || responder == self.window {
                let previous = self.alternate.replace(Scene {
                    key: String::new(),
                    root: self.root,
                    views: std::mem::take(&mut self.views),
                    ui: std::mem::take(&mut self.ui),
                });
                let _: () = msg_send![self.root,setHidden:true];
                self.root = null_mut();
                if let Some(scene) = previous {
                    self.root = scene.root;
                    self.views = scene.views;
                    self.ui = scene.ui;
                }
                switching = true;
            } else if let Some(old) = self.alternate.take() {
                let _: () = msg_send![old.root, removeFromSuperview];
            }
        }
        if self.full {
            // Baseline mode is isolated from all reusable roots.
            self.cache.clear();
            self.container = null_mut();
            self.root = null_mut();
        } else if self.container.is_null() {
            self.container = make(
                class!(NSView),
                frame(0., 0., w as f64 * self.scale, h as f64 * self.scale),
            );
            let _: () = msg_send![self.window,setContentView:self.container];
            // Scale once at the content boundary. Shared decorations move
            // between a scene and this container without changing their frames.
            let _: () = msg_send![self.container,setBoundsSize:NSSize::new(w as f64,h as f64)];
            self.root = null_mut();
        } else if next != self.scene {
            let _: bool = msg_send![self.window,makeFirstResponder:null_mut::<Obj>()];
            let restored = next
                .as_deref()
                .and_then(|name| self.cache.iter().position(|s| s.key == name))
                .map(|i| self.cache.remove(i));
            if let Some(key) = self.scene.take().filter(|_| {
                !self
                    .ui
                    .items
                    .iter()
                    .any(|i| matches!(i.kind, Kind::Field(true)))
            }) {
                let _: () = msg_send![self.root,setHidden:true];
                self.cache.push(Scene {
                    key,
                    root: self.root,
                    ui: std::mem::take(&mut self.ui),
                    views: std::mem::take(&mut self.views),
                });
                if self.cache.len() > 2 {
                    let evicted = self.cache.remove(0);
                    let _: () = msg_send![evicted.root, removeFromSuperview];
                }
            } else {
                let _: () = msg_send![self.root, removeFromSuperview];
            }
            self.root = null_mut();
            self.areas.clear();
            if let Some(scene) = restored {
                self.root = scene.root;
                self.views = scene.views;
                self.ui = scene.ui;
            }
        }
        self.scene = next;
        let entering = shared
            && (self.root.is_null()
                || (self.ui.dark == ui.dark && self.ui.items.len() != ui.items.len()));
        self.mount(ui, switching, theme_change, false);
        self.apply_scroll_requests();
        if !surface::empty() {
            let (shown, scale) = surface_state(self.window, self.scale);
            surface::sync(&mut *self.app, &self.ui, shown, scale);
        }
        accessibility::sync(&self.ui);
        if entering {
            self.offer_preview();
        }
    }

    // AppKit measures from the bottom edge, so a new height moves every view
    // that keeps its place in the model.
    unsafe fn fit_root(&self) {
        if self.root.is_null() {
            return;
        }
        let (w, h) = self.app.size();
        let before: NSRect = msg_send![self.root, frame];
        if before.size == NSSize::new(w as f64, h as f64) {
            return;
        }
        let shift = h as f64 - before.size.height;
        let _: () = msg_send![self.root,setFrameSize:NSSize::new(w as f64,h as f64)];
        if shift != 0. {
            let direct = self.views.iter().enumerate();
            let direct = direct.filter(|(i, _)| self.ui.scroll_of(*i).is_none());
            let areas = self.areas.iter().map(|area| &area.view);
            for &view in direct.map(|(_, view)| view).chain(areas) {
                let position: NSRect = msg_send![view, frame];
                let origin = NSPoint::new(position.origin.x, position.origin.y + shift);
                let _: () = msg_send![view,setFrameOrigin:origin];
            }
        }
    }

    unsafe fn mount(&mut self, ui: Ui, switching: bool, theme_change: bool, parked: bool) {
        let (w, h) = self.app.size();
        let fresh = self.root.is_null();
        let root: Id = if fresh {
            // Only the standalone baseline root is itself a content view.
            let scale = if self.full { self.scale } else { 1.0 };
            let v = make(
                class!(NSView),
                frame(0., 0., w as f64 * scale, h as f64 * scale),
            );
            pointer::add_tracking_area(v, self.window);
            let _: () = msg_send![v,setBoundsSize:NSSize::new(w as f64,h as f64)];
            if !crate::frame::popup().is_some_and(|popup| popup.transparent) {
                paint(v, Fill::Card, 0);
            }
            v
        } else {
            if switching && self.app.observes_window_events() {
                self.fit_root();
            }
            self.root
        };
        let old = std::mem::replace(&mut self.ui, ui);
        self.ui.keep_scroll(&old);
        // Items of a scroll area have their own parent, so the lists of
        // children are set together after the loop.
        let areas = !self.ui.scrolls.is_empty() || !old.scrolls.is_empty();
        #[cfg(feature = "diagnostics")]
        let _cost_appearance = crate::timing::stage("appearance");
        let appearance_name = if self.ui.dark {
            "NSAppearanceNameDarkAqua"
        } else {
            "NSAppearanceNameAqua"
        };
        let current: Id = msg_send![self.window, appearance];
        let desired: Id = msg_send![class!(NSAppearance),appearanceNamed:&*ns(appearance_name)];

        let pinned: Id = msg_send![root, appearance];
        let system = self.app.system_window_appearance();
        #[cfg(feature = "diagnostics")]
        let system = system && !self.force_window_theme;
        let local = if system || self.appearance_key.is_some() {
            desired
        } else {
            null_mut()
        };
        if pinned != local {
            let _: () = msg_send![root,setAppearance:local];
        }
        let chrome = if system { null_mut() } else { desired };
        if current != chrome {
            let _: () = msg_send![self.window,setAppearance:chrome];
        }
        #[cfg(feature = "diagnostics")]
        let _reconcile = list_measure::span("reconcile");
        #[cfg(feature = "diagnostics")]
        drop(_cost_appearance);
        #[cfg(feature = "diagnostics")]
        let _cost_reconcile = crate::timing::stage("reconcile");
        let layout = rows::Layout::new(&self.ui);
        let prior_layout = rows::Layout::new(&old);
        let mapping = if fresh {
            vec![None; self.ui.items.len()]
        } else {
            rows::plan(&layout, &prior_layout, &self.views, self.window)
        };
        let widths = layout.widths;
        let reorder = !fresh
            && mapping
                .iter()
                .enumerate()
                .any(|(i, m)| m.is_some_and(|j| j != i));
        // AppKit also detaches hidden siblings when installing a new order.
        // Native matches can reorder views after the core diff.
        if reorder && !self.buttons.slots.is_empty() {
            self.release_buttons();
        }
        // A sibling moving does not invalidate an unclaimed, compatible
        // control at the same index. Never take a view already mapped elsewhere.
        let claimed = reorder.then(|| {
            let mut used = vec![false; self.views.len()];
            for &j in mapping.iter().flatten() {
                used[j] = true;
            }
            used
        });
        #[cfg(feature = "diagnostics")]
        drop(_reconcile);
        #[cfg(feature = "diagnostics")]
        drop(_cost_reconcile);
        #[cfg(feature = "diagnostics")]
        let _cost_items = crate::timing::stage("items");
        // A series of individual substitutions repeatedly invalidates the
        // same parent. Install the final order once, retaining live editors.
        // Prepared buttons have extra hidden siblings outside the mapping.
        let batch = !areas
            && (reorder
                || (self.buttons.slots.is_empty()
                    && (mapping.len().abs_diff(self.views.len()) > 1
                        || mapping.iter().filter(|m| m.is_none()).nth(1).is_some())));
        let mut views = Vec::with_capacity(mapping.len());
        let mut focus_changed = fresh || reorder || mapping.len() != self.views.len();
        let layout = rows::Layout {
            ui: &self.ui,
            widths,
        };
        self.fields.clear();
        for (i, it) in self.ui.items.iter().enumerate() {
            if let Some(j) = mapping[i] {
                let v = self.views[j];
                if i != j
                    && !it.action.is_empty()
                    && !matches!(it.kind, Kind::TextArea | Kind::Tree(_))
                {
                    let _: () = msg_send![v,setTag:i as isize];
                }
                if matches!(it.kind, Kind::Btn(_))
                    && let Some(part) = self.ui.picker_part(i)
                    && Some(part) != old.picker_part(j)
                {
                    picker_accessibility(v, part);
                }
                if it.action != old.items[j].action
                    && matches!(it.kind, Kind::Btn(Button::Row | Button::ActiveRow))
                {
                    rows::rebind(v, &self.ui, i);
                }
                if matches!(
                    it.kind,
                    Kind::Check(_) | Kind::Switch(_) | Kind::Radio { .. } | Kind::Range(_)
                ) && layout.place(i).1 != prior_layout.place(j).1
                {
                    let (rect, height) = layout.placement(i, h);
                    let _: () = msg_send![v,setFrame:appkit_frame(rect,height)];
                    focus_changed = true;
                }
                match it.kind {
                    Kind::Icon(..) | Kind::Box(..) => {
                        if layout.place(i).1 != prior_layout.place(j).1 {
                            let (rect, height) = layout.placement(i, h);
                            let _: () = msg_send![v,setFrame:appkit_frame(rect,height)];
                        }
                        match (&old.items[j].kind, &it.kind) {
                            (Kind::Icon(..), Kind::Icon(..)) => {
                                update_symbol(v, &old.items[j], it, &self.ui)
                            }
                            (Kind::Box(before, r), Kind::Box(fill, radius))
                                if before != fill || r != radius =>
                            {
                                paint(v, *fill, *radius)
                            }
                            _ => {}
                        }
                    }
                    Kind::Text(style) => {
                        let prev = &old.items[j];
                        if layout.place(i).1 != prior_layout.place(j).1 {
                            let (rect, height) = layout.placement(i, h);
                            let mut frame = appkit_frame(rect, height);
                            fit_label(&mut frame, &it.text, style);
                            let _: () = msg_send![v,setFrame:frame];
                        }
                        labels::update(v, prev, it, style, old.theme, self.ui.theme);
                    }
                    // The look holds the colors.
                    Kind::Btn(_) if self.ui.looks.contains_key(&i) => {}
                    Kind::Check(_) => {
                        let prev = &old.items[j];
                        if prev.text != it.text {
                            let title = ns(&it.text);
                            let _: () = msg_send![v,setTitle:&*title];
                            states::check_name(v, &title);
                        }
                    }
                    Kind::Btn(style)
                        if it.kind != old.items[j].kind
                            || layout.place(i).1 != prior_layout.place(j).1 =>
                    {
                        if layout.place(i).1 != prior_layout.place(j).1 {
                            let (rect, height) = layout.placement(i, h);
                            let _: () = msg_send![v,setFrame:appkit_frame(rect,height)];
                        }
                        if it.kind != old.items[j].kind || self.ui.theme != old.theme {
                            button_appearance(v, &self.ui, style, &it.text);
                        }
                    }
                    Kind::Btn(Button::Row | Button::Plain) if self.ui.dark != old.dark => {
                        row_tint(v, self.ui.theme);
                    }
                    Kind::Btn(style)
                        if self.ui.theme.button_colors(style) != old.theme.button_colors(style)
                            || (self.ui.dark != old.dark
                                && matches!(style, Button::Selected | Button::ActiveRow)) =>
                    {
                        button_appearance(v, &self.ui, style, &it.text);
                    }
                    Kind::Field(_) => {
                        if it.text != old.items[j].text {
                            let hint = ns(&it.text);
                            let _: () = msg_send![v,setPlaceholderString:&*hint];
                            states::cell_label(v, &hint);
                            looks::redress(v, it);
                        }
                        let (rect, h) = layout.placement(i, h);
                        let width = editor_width(&self.ui, &it.action, rect[2]);
                        editing::move_field(v, appkit_frame([rect[0], rect[1], width, rect[3]], h));
                        let wanted = self.app.value(&it.action);
                        let editor: Id = msg_send![v, currentEditor];
                        let marked: bool = !editor.is_null() && msg_send![editor, hasMarkedText];
                        let current: *const NSString = if editor.is_null() {
                            msg_send![v, stringValue]
                        } else {
                            msg_send![editor, string]
                        };
                        if !marked && (*current).to_string() != wanted {
                            if !editor.is_null() && self.ui.edits_while_typing(&it.action) {
                                typing::replace(editor, wanted);
                            } else {
                                let value = ns(wanted);
                                let _: () = msg_send![v,setStringValue:&*value];
                                if !editor.is_null() {
                                    let _: () = msg_send![editor,setString:&*value];
                                }
                            }
                        }
                        self.fields.push((it.action.clone(), v, false));
                    }
                    Kind::TextArea => {
                        if it.text != old.items[j].text {
                            let name = ns(&it.text);
                            let _: () = msg_send![editing::editor(v),setAccessibilityLabel:&*name];
                        }
                        let (rect, h) = layout.placement(i, h);
                        editing::move_area(v, appkit_frame(rect, h));
                        let text = self.app.value(&it.action);
                        let marked: bool = msg_send![editing::editor(v), hasMarkedText];
                        if !marked && editing::text(v) != text {
                            if self.ui.edits_while_typing(&it.action) {
                                typing::replace(editing::editor(v), text);
                            } else {
                                editing::set_text(v, text);
                            }
                        }
                        self.fields.push((it.action.clone(), v, true));
                    }
                    Kind::Calendar(date) => {
                        if calendar::value(v) != Some(date) {
                            calendar::set(v, date);
                        }
                    }
                    Kind::Range(range) => {
                        let value = range.value(self.app.value(&it.action));
                        let current: i32 = msg_send![v, intValue];
                        if current != value {
                            let _: () = msg_send![v,setIntValue:value];
                        }
                    }
                    Kind::Switch(on) | Kind::Radio { on, .. } => {
                        let state: isize = msg_send![v, state];
                        if state != isize::from(on) {
                            let _: () = msg_send![v,setState:isize::from(on)];
                        }
                    }
                    Kind::Image(_) => {
                        let (rect, height) = layout.placement(i, h);
                        let wanted = appkit_frame(rect, height);
                        let current: NSRect = msg_send![v, frame];
                        if current != wanted {
                            let _: () = msg_send![v, setFrame:wanted];
                        }
                    }
                    Kind::NativeSurface(_) => {
                        let (rect, h) = layout.placement(i, h);
                        place_surface(v, rect, h);
                    }
                    _ => {}
                }
                views.push(v);
                continue;
            }
            if !fresh && i < self.views.len() && !claimed.as_ref().is_some_and(|used| used[i]) {
                let prev = &old.items[i];
                let v = self.views[i];
                let here = layout.place(i);
                let there = prior_layout.place(i);
                let moved = here.1 != there.1;
                if here.0 == there.0
                    && (!moved
                        || matches!(
                            it.kind,
                            Kind::Text(_)
                                | Kind::Box(..)
                                | Kind::Progress(_)
                                | Kind::Icon(..)
                                | Kind::Image(_)
                                | Kind::Tree(_)
                        )
                        || (matches!(it.kind, Kind::Btn(_))
                            && it.kind == prev.kind
                            && self.ui.picker_part(i).is_none()
                            && old.picker_part(i).is_none()
                            && !self.ui.looks.contains_key(&i)))
                    && it.action == prev.action
                    && self.ui.looks.contains_key(&i) == old.looks.contains_key(&i)
                    && self.ui.is_segment(i) == old.is_segment(i)
                    && self.ui.blockers.contains(&i) == old.blockers.contains(&i)
                {
                    let place = || {
                        let (rect, height) = layout.placement(i, h);
                        appkit_frame(rect, height)
                    };
                    match (&prev.kind, &it.kind) {
                        // Keep the native target, first responder and keyboard loop.
                        // Picker roles, custom looks and indirect names need their
                        // own setup. Leave those transitions to make_button.
                        (Kind::Btn(a), Kind::Btn(b))
                            if a == b
                                && (moved || it.text != prev.text)
                                && it.handler == prev.handler
                                && !self.ui.looks.contains_key(&i)
                                && self.ui.picker_part(i).is_none()
                                && old.picker_part(i).is_none()
                                && !it.text.trim().is_empty()
                                && !prev.text.trim().is_empty()
                                && self.ui.accessible_name(i) == it.text
                                && old.accessible_name(i) == prev.text =>
                        {
                            if moved {
                                let _: () = msg_send![v,setFrame:place()];
                            }
                            let title = ns(&it.text);
                            if *b == Button::Normal {
                                button_title::update(
                                    v,
                                    &title,
                                    !moved
                                        && !it.text.contains(['\r', '\n'])
                                        && !self.ui.disables(i),
                                );
                            } else if *b == Button::Danger {
                                let _: () = msg_send![v,setTitle:&*title];
                            }
                            if *b != Button::Normal {
                                button_appearance(v, &self.ui, *b, &it.text);
                            }
                            let _: () = msg_send![v,setAccessibilityLabel:&*title];
                            views.push(v);
                            continue;
                        }
                        // A gradient has its own layer class, so it gets a new view.
                        (Kind::Box(before, _), Kind::Box(fill, radius))
                            if !matches!(before, Fill::Gradient(_))
                                && !matches!(fill, Fill::Gradient(_)) =>
                        {
                            if moved {
                                let _: () = msg_send![v,setFrame:place()];
                            }
                            if prev.kind != it.kind {
                                paint(v, *fill, *radius);
                            }
                            views.push(v);
                            continue;
                        }
                        (Kind::Image(before), Kind::Image(after))
                            if it.text == prev.text
                                && before.is_decoration() == after.is_decoration() =>
                        {
                            if moved {
                                let _: () = msg_send![v,setFrame:place()];
                            }
                            images::replace(v, after);
                            views.push(v);
                            continue;
                        }
                        (Kind::Icon(..), Kind::Icon(..))
                            if self.ui.picker_part(i.saturating_sub(1))
                                == old.picker_part(i.saturating_sub(1)) =>
                        {
                            if moved {
                                let _: () = msg_send![v,setFrame:place()];
                            }
                            update_symbol(v, prev, it, &self.ui);
                            views.push(v);
                            continue;
                        }
                        (Kind::Text(a), Kind::Text(b))
                            if prev.centered == it.centered
                                && crate::fonts::same_face(*a, *b)
                                // A custom font's height follows its glyphs.
                                && (b.custom_font().is_none()
                                    || crate::fonts::text_height(&prev.text, *a)
                                        == crate::fonts::text_height(&it.text, *b))
                                && prev.text.lines().count().max(1)
                                    == it.text.lines().count().max(1) =>
                        {
                            if moved {
                                let mut rect = place();
                                fit_label(&mut rect, &it.text, *b);
                                let _: () = msg_send![v,setFrame:rect];
                            }
                            labels::update(v, prev, it, *b, old.theme, self.ui.theme);
                            views.push(v);
                            continue;
                        }
                        (Kind::Tree(before), Kind::Tree(model))
                            if it.text == prev.text
                                && it.handler == prev.handler
                                && before.roots == model.roots =>
                        {
                            tree::update(v, moved.then(place), before, model);
                            focus_changed |= moved;
                            views.push(v);
                            continue;
                        }
                        (Kind::Calendar(_), Kind::Calendar(date)) => {
                            if calendar::value(v) != Some(*date) {
                                calendar::set(v, *date);
                            }
                            if it.text != prev.text {
                                states::cell_label(v, &ns(&it.text));
                            }
                            views.push(v);
                            continue;
                        }
                        (Kind::Progress(_), Kind::Progress(p)) => {
                            if moved {
                                let _: () = msg_send![v,setFrame:place()];
                            }
                            let _: () = msg_send![v,setDoubleValue:p.clamp(0.,1.)*100.];
                            views.push(v);
                            continue;
                        }
                        (Kind::Check(_), Kind::Check(on)) | (Kind::Switch(_), Kind::Switch(on)) => {
                            if prev.text != it.text {
                                let title = ns(&it.text);
                                if matches!(it.kind, Kind::Check(_)) {
                                    let _: () = msg_send![v,setTitle:&*title];
                                    states::check_name(v, &title);
                                } else {
                                    let _: () = msg_send![v,setAccessibilityLabel:&*title];
                                }
                            }
                            // mixed::sync applies all three check box states once.
                            if matches!(it.kind, Kind::Switch(_)) {
                                let _: () = msg_send![v,setState:isize::from(*on)];
                            }
                            views.push(v);
                            continue;
                        }
                        (Kind::Radio { group: before, .. }, Kind::Radio { on, group })
                            if prev.text == it.text && before == group =>
                        {
                            let _: () = msg_send![v,setState:isize::from(*on)];
                            views.push(v);
                            continue;
                        }
                        (
                            Kind::Btn(Button::Row | Button::ActiveRow),
                            Kind::Btn(Button::Row | Button::ActiveRow),
                        )
                        | (
                            Kind::Btn(Button::Plain | Button::Selected),
                            Kind::Btn(Button::Plain | Button::Selected),
                        ) if !moved
                            && it.text == prev.text
                            && self.ui.accessible_name(i) == old.accessible_name(i)
                            && self.ui.picker_part(i) == old.picker_part(i) =>
                        {
                            if let Kind::Btn(style) = it.kind
                                && !self.ui.looks.contains_key(&i)
                            {
                                button_appearance(v, &self.ui, style, &it.text);
                            }
                            views.push(v);
                            continue;
                        }
                        _ => {}
                    }
                }
            }
            if !fresh && !switching && (areas || batch) {
                if let Some(view) = self.detached.take_label(&self.ui, i, h) {
                    focus_changed |= old.items.get(i).is_some_and(|it| !it.action.is_empty());
                    views.push(view);
                    continue;
                }
                if let Some(view) = self.detached.take(&self.ui, i) {
                    let (rect, height) = layout.placement(i, h);
                    let _: () = msg_send![view,setFrame:appkit_frame(rect,height)];
                    let _: () = msg_send![view,setTag:i as isize];
                    let _: () = msg_send![view,setTarget:self.target];
                    views.push(view);
                    focus_changed = true;
                    continue;
                }
            }
            #[cfg(feature = "diagnostics")]
            let _create = list_measure::span("create");
            #[cfg(feature = "diagnostics")]
            let _cost_create = crate::timing::stage("create");
            #[cfg(feature = "diagnostics")]
            let _cost_kind = crate::timing::stage(match it.kind {
                Kind::Btn(_) => "new_button",
                Kind::Text(_) => "new_label",
                Kind::Field(_) | Kind::TextArea => "new_editor",
                Kind::Box(..) | Kind::Icon(..) => "new_decoration",
                _ => "new_other",
            });
            self.created += 1;
            let (rect, h) = layout.placement(i, h);
            let width = rect[2];
            let mut r = appkit_frame(rect, h);
            let title = std::cell::LazyCell::new(|| ns(&it.text));
            let v: Id = match &it.kind {
                Kind::NativeSurface(name) => {
                    let view = make(class!(NSView), r);
                    let _: () = msg_send![view,setWantsLayer:true];
                    let layer: Id = msg_send![view, layer];
                    let _: () = msg_send![layer,setMasksToBounds:true];
                    surface::created(name, NativeHandle::AppKit(handle(view)));
                    view
                }
                Kind::Image(raster) => images::create(r, raster, &it.text),
                Kind::Tree(model) => tree::create(r, &it.text, model, self.target),
                Kind::Box(fill, radius) => {
                    let view = make(panel_class(self.ui.blockers.contains(&i)), r);
                    paint(view, *fill, *radius);
                    view
                }
                Kind::Text(s) => {
                    let grouped = self
                        .ui
                        .scroll_of(i)
                        .is_some_and(|n| layout.widths[n].is_some());
                    static_text::create(it, *s, self.ui.theme, r, grouped)
                }
                Kind::Icon(symbol, s) => {
                    let view = make_icon(decoration(true), r);
                    // Scaled icons fit inside their frame. Without clipping,
                    // AppKit may invalidate every retained icon on a scroll.
                    if self.ui.scroll_of(i).is_some() && !self.ui.shadows.contains_key(&i) {
                        let _: () = msg_send![view,setClipsToBounds:true];
                    }
                    if let Some(icon) = self.ui.vector_icon(symbol) {
                        items::vector_icon(view, icon, r.size);
                    } else {
                        set_symbol(view, symbol);
                    }
                    let _: () = msg_send![view,setImageScaling:3_usize];
                    let _: () = msg_send![view,setContentTintColor:color(s.rgb())];
                    view
                }
                Kind::Btn(_) => make_button(&self.ui, i, r, &title, self.full, self.target),
                Kind::Field(secret) => {
                    r.size.width = f64::from(editor_width(&self.ui, &it.action, width));
                    let view = make(editing::field_class(*secret), r);
                    let _: () = msg_send![view,setBezelStyle:1_usize];
                    let _: () = msg_send![view,setFont:font(Style::Body)];
                    let cell: Id = msg_send![view, cell];
                    let _: () = msg_send![cell,setUsesSingleLineMode:true];
                    let _: () = msg_send![view,setPlaceholderString:&**title];
                    let _: () = msg_send![view,setStringValue:&*ns(self.app.value(&it.action))];
                    let _: () = msg_send![view,setDelegate:self.target];
                    let _: () = msg_send![view,setTarget:self.target];
                    let _: () = msg_send![view,setAction:sel!(activate:)];
                    let _: () = msg_send![cell,setSendsActionOnEndEditing:false];
                    states::cell_label(view, &title);
                    self.fields.push((it.action.clone(), view, false));
                    view
                }
                Kind::TextArea => {
                    let view =
                        editing::create(&self.ui, i, r, self.app.value(&it.action), self.scale);
                    let _: () = msg_send![editing::editor(view),setDelegate:self.target];
                    self.fields.push((it.action.clone(), view, true));
                    view
                }
                Kind::Calendar(date) => calendar::create(r, &it.text, *date, self.target),
                Kind::Range(range) => {
                    let view = make(class!(NSSlider), r);
                    let _: () = msg_send![view,setMinValue:range.min() as f64];
                    let _: () = msg_send![view,setMaxValue:range.max() as f64];
                    let _: () = msg_send![view,setAllowsTickMarkValuesOnly:false];
                    let _: () = msg_send![view,setIntValue:range.value(self.app.value(&it.action))];
                    let _: () = msg_send![view,setContinuous:true];
                    let _: () = msg_send![view,setTarget:self.target];
                    let _: () = msg_send![view,setAction:sel!(activate:)];
                    states::cell_label(view, &title);
                    view
                }
                Kind::Radio { on, group } => {
                    let segment = self.ui.is_segment(i);
                    let class = if segment {
                        editing::segment_class()
                    } else {
                        editing::radio_class()
                    };
                    let view = make(class, r);
                    let _: () = msg_send![view,setButtonType:4_usize];
                    if segment {
                        // NSNoImage. `looks::sync` draws the rest.
                        let _: () = msg_send![view,setImagePosition:0_usize];
                    }
                    let _: () = msg_send![view,setAccessibilityElement:true];
                    let _: () = msg_send![view,setAccessibilityLabel:&**title];
                    let _: () = msg_send![view,setTitle:&**title];
                    let _: () = msg_send![view,setTarget:self.target];
                    let _: () = msg_send![view,setAction:editing::radio_action(self.target, group)];
                    let _: () = msg_send![view,setState:isize::from(*on)];
                    view
                }
                Kind::Switch(on) => {
                    let view = make(class!(NSSwitch), r);
                    let _: () = msg_send![view,setState:isize::from(*on)];
                    let _: () = msg_send![view,setTarget:self.target];
                    let _: () = msg_send![view,setAction:sel!(activate:)];
                    let _: () = msg_send![view,setAccessibilityLabel:&**title];
                    view
                }
                Kind::Check(on) => {
                    // The model supplies the frame. The convenience constructor
                    // would measure the cell with sizeToFit first.
                    let view = make(class!(NSButton), r);
                    let _: () = msg_send![view,setButtonType:3_usize]; // NSSwitchButton
                    let _: () = msg_send![view,setTitle:&**title];
                    let _: () = msg_send![view,setTarget:self.target];
                    let _: () = msg_send![view,setAction:sel!(activate:)];
                    let _: () = msg_send![view,setState:isize::from(*on)];
                    view
                }
                Kind::Progress(p) => {
                    let view = make(class!(NSProgressIndicator), r);
                    let _: () = msg_send![view,setIndeterminate:false];
                    let _: () = msg_send![view,setDoubleValue:p.clamp(0.,1.)*100.];
                    view
                }
                Kind::IndeterminateProgress => {
                    let view = make(class!(NSProgressIndicator), r);
                    items::progress_bar(view);
                    view
                }
            };
            if matches!(it.kind, Kind::Icon(..)) && i > 0 && self.ui.picker_part(i - 1).is_some() {
                let _: () = msg_send![v,setAccessibilityElement:false];
            }
            if !it.action.is_empty() && !matches!(it.kind, Kind::TextArea | Kind::Tree(_)) {
                let _: () = msg_send![v,setTag:i as isize];
                if !rows::list_button(it) {
                    let identifier = ns(&it.action);
                    let _: () = msg_send![v,setAccessibilityIdentifier:&*identifier];
                    if matches!(it.kind, Kind::Btn(_)) {
                        let cell: Id = msg_send![v, cell];
                        let _: () = msg_send![cell,setAccessibilityIdentifier:&*identifier];
                    }
                }
            }
            if let Some(open) = picker_open(&self.ui, it)
                && !self.ui.looks.contains_key(&i)
            {
                let edge = if open { 2. } else { 1. };
                r.origin.x -= 6.;
                r.origin.y -= edge;
                r.size.width += 12.;
                r.size.height += edge * 2.;
            }
            if !matches!(it.kind, Kind::Text(_)) {
                let _: () = msg_send![v,setFrame:r];
            }
            if matches!(it.kind, Kind::NativeSurface(_)) {
                place_surface(v, rect, h);
            }
            if matches!(it.kind, Kind::Calendar(_)) {
                calendar::fit(v, r);
            }
            if areas || batch {
                focus_changed |= !it.action.is_empty()
                    || old
                        .items
                        .get(i)
                        .is_some_and(|prior| !prior.action.is_empty());
            } else if fresh || i >= self.views.len() {
                let _: () = msg_send![root,addSubview:v];
            } else {
                focus_changed |= !it.action.is_empty() || !old.items[i].action.is_empty();
                let _: () = msg_send![root,replaceSubview:self.views[i],with:v];
            }
            views.push(v);
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_items);
        #[cfg(feature = "diagnostics")]
        let _cost_indicators = crate::timing::stage("indicators");
        // Keep native glyphs legible on tinted cards, including reused views.
        let needs_edge = |i: usize| {
            let item = &self.ui.items[i];
            matches!(
                item.kind,
                Kind::Check(_) | Kind::Radio { .. } | Kind::Range(_) | Kind::Switch(_)
            ) && !self.ui.is_segment(i)
                && (fresh
                    || self.ui.theme != old.theme
                    || self.ui.dark != old.dark
                    || mapping[i].is_none_or(|j| {
                        // The indicator path is in local coordinates.
                        self.ui.place(i).1[2..] != old.place(j).1[2..]
                            || item.text != old.items[j].text
                    }))
        };
        if (0..views.len()).any(needs_edge) {
            // The exported constants have different values from their symbol names.
            let appearance: Id = if self.ui.dark {
                msg_send![class!(NSAppearance),appearanceNamed:NSAppearanceNameAccessibilityHighContrastDarkAqua]
            } else {
                msg_send![class!(NSAppearance),appearanceNamed:NSAppearanceNameAccessibilityHighContrastAqua]
            };
            // A zero-offset shadow follows the native thumb during tracking.
            // Keep it tight so the edge does not obscure adjacent labels.
            let edge: Id = msg_send![class!(NSShadow), new];
            let _: () = msg_send![edge,setShadowOffset:NSSize::new(0.0,0.0)];
            let _: () = msg_send![edge,setShadowBlurRadius:1.5_f64];
            let _: () = msg_send![edge,setShadowColor:color(self.ui.theme.ink(Style::Muted))];
            for (i, (it, &v)) in self.ui.items.iter().zip(&views).enumerate() {
                if needs_edge(i) {
                    let _: () = msg_send![v,setAppearance:appearance];
                    let _: () = msg_send![v,setWantsLayer:true];
                    if matches!(it.kind, Kind::Check(_) | Kind::Radio { .. }) {
                        indicator_edge(
                            v,
                            matches!(it.kind, Kind::Radio { .. }),
                            color(self.ui.theme.ink(Style::Muted)),
                        );
                    } else {
                        let _: () = msg_send![v,setShadow:edge];
                    }
                }
            }
            let _: () = msg_send![edge, release];
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_indicators);
        let rotated = reorder
            && !switching
            && layout.rotated(&prior_layout, &mapping)
            && mapping
                .iter()
                .zip(&views)
                .all(|(&slot, &view)| slot.is_some_and(|j| self.views[j] == view));
        #[cfg(feature = "diagnostics")]
        let _cost_arrange = crate::timing::stage("arrange");
        let retiring = if !fresh && !switching && (areas || batch) {
            self.detached
                .collect(&old, &self.views, &views, self.window)
        } else {
            vec![]
        };
        if fresh {
            self.areas.clear();
        }
        if areas {
            #[cfg(feature = "diagnostics")]
            let _arrange = list_measure::span("arrange");
            let widths = layout.widths;
            self.areas = scroll::arrange(
                root,
                &mut self.ui,
                (&old, &self.areas),
                &views,
                h,
                &widths,
                rotated,
            );
        } else if batch {
            scroll::set_children(root, &views);
        } else if !fresh {
            for &v in self.views.iter().skip(views.len()) {
                let _: () = msg_send![v, removeFromSuperview];
            }
        }
        self.detached.store_labels(retiring);
        self.root = root;
        if self.full {
            let _: () = msg_send![self.window,setContentView:root];
        } else if fresh {
            if parked {
                let _: () = msg_send![root,setHidden:true];
            }
            let _: () = msg_send![self.container,addSubview:root];
        }
        if switching && !fresh {
            let _: () = msg_send![root,setHidden:false];
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_arrange);
        #[cfg(feature = "diagnostics")]
        let _cost_sync = crate::timing::stage("sync");
        if focus_changed
            && !fresh
            && !switching
            && controls::same_focus_order(&old, &self.views, &self.ui, &views)
        {
            focus_changed = false;
        }
        let previous = std::mem::replace(&mut self.views, views);
        tooltips::sync(&self.ui, &old, &self.views, &previous, (w, h));
        states::sync(&self.ui, &old, &self.views, self.window);
        screen_gaps::sync_read_only(&self.ui, &old, &self.views);
        mixed::sync(&self.ui, &self.views);
        accent::sync(&self.ui, &self.views, &old, &previous);
        looks::sync(&self.ui, &old, &self.views, &previous);
        self.sync_bars();
        for (index, (item, &view)) in self.ui.items.iter().zip(&self.views).enumerate() {
            if let Kind::Radio { on, .. } = item.kind {
                if previous.get(index) == Some(&view) && old.items[index].kind == item.kind {
                    continue;
                }
                let number: Id = msg_send![class!(NSNumber),numberWithBool:on];
                let _: () = msg_send![view,setAccessibilityValue:number];
            }
        }
        if theme_change {
            self.schedule_buttons();
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_sync);
        if focus_changed || switching {
            #[cfg(feature = "diagnostics")]
            let _cost_focus = crate::timing::stage("focus");
            tabbing::update(self.window, rotated && self.root_has_keyboard());
        }
        let title: *const NSString = msg_send![self.window, title];
        if fresh || (*title).to_string() != self.app.title() {
            let _: () = msg_send![self.window,setTitle:&*ns(self.app.title())];
        }
        menu::sync(&*self.app);
        if WINDOWS.with(|windows| windows.root() == Some(windows.current())) {
            tray::sync(self.app.tray_icon());
        }
    }
}
pub(crate) use menu::context_menu;
#[cfg(feature = "diagnostics")]
mod list_measure;
#[cfg(feature = "diagnostics")]
mod measure;
#[cfg(feature = "diagnostics")]
pub use list_measure::prepare_comparison_window;
#[cfg(feature = "diagnostics")]
pub use measure::measure_actions;
#[cfg(feature = "diagnostics")]
pub fn measure_list(model: impl Application + 'static, probe: Box<dyn crate::ListProbe>) {
    list_measure::run(model, probe);
}
#[cfg(feature = "diagnostics")]
pub fn comparison_wheel(rows: i32) {
    list_measure::comparison_wheel(rows);
}
pub type Scenario<'a> = (&'a str, &'a str, &'a str);
#[cfg(feature = "diagnostics")]
pub fn benchmark(model: impl Application + 'static, field: &str, sets: &[Scenario<'_>]) {
    start(model, &[], Some((field, sets)), None)
}
pub fn run(model: impl Application + 'static) {
    start(model, &[], None, None)
}
/// Build each requested native hierarchy on the main thread without entering the event loop.
#[cfg(feature = "diagnostics")]
pub fn verify(model: impl Application + Clone + 'static, actions: &[String]) {
    assert!(!actions.is_empty());
    start(
        model.clone(),
        actions,
        None,
        Some(&|| Box::new(model.clone())),
    );
}
// NSRunLoop alone only queues AppKit activation events. Service them before
// asking a native control to become first responder, just like NSApp.run.
#[cfg(feature = "diagnostics")]
unsafe fn pump_gallery(app: Id, seconds: f64) {
    let end: Id = msg_send![class!(NSDate),dateWithTimeIntervalSinceNow:seconds];
    let mode = ns("kCFRunLoopDefaultMode");
    loop {
        let event: Id = msg_send![app,nextEventMatchingMask:usize::MAX,untilDate:end,inMode:&*mode,dequeue:true];
        if event.is_null() {
            break;
        }
        let _: () = msg_send![app,sendEvent:event];
        let remaining: f64 = msg_send![end, timeIntervalSinceNow];
        if remaining <= 0.0 {
            break;
        }
    }
    let _: () = msg_send![app, updateWindows];
}

// The verifier needs every position delivered to the model, including
// changes for which the mounted rows were already sufficient. Comparing with
// just the final position can choose a different direction of overscan.
#[cfg(feature = "diagnostics")]
fn verification_ui(
    model: &mut dyn Application,
    steps: &[crate::scroll::VerificationStep],
    current: &Ui,
    size: (i32, i32),
) -> Ui {
    use crate::scroll::VerificationStep;
    let mut last = None;
    for step in steps {
        match step {
            VerificationStep::Render => {
                let mut next = model
                    .render()
                    .settled(current, size, &crate::fonts::label_width);
                crate::scroll::take_requests(model, &mut next);
                last = Some(next);
            }
            VerificationStep::Scrolled(key, position, redraw) => {
                assert_eq!(
                    model.scrolled(key, *position),
                    *redraw,
                    "scroll {key} {position:?}"
                );
            }
        }
    }
    last.expect("a verified action must render")
}

#[cfg(feature = "diagnostics")]
unsafe fn settle_slides(app: Id) {
    crate::slide::settle(
        || HOST.with(|h| h.borrow().as_ref().unwrap().clock.1.active()),
        || autoreleasepool(|_| unsafe { pump_gallery(app, 0.02) }),
    );
}

#[cfg(feature = "diagnostics")]
unsafe fn focus_preview(host: &Host, page: &str, ordinal: usize) {
    let window = host.window;
    let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
    let Some((index, item)) = crate::preview_controls(&host.ui).nth(ordinal) else {
        println!("FOCUS {page} target=none");
        return;
    };
    let view = host.views[index];
    let target: Id = if matches!(item.kind, Kind::Tree(_) | Kind::TextArea) {
        msg_send![view, documentView]
    } else {
        view
    };
    let accepted: bool = msg_send![window,makeFirstResponder:target];
    let responder: Id = msg_send![window, firstResponder];
    let focused = accepted
        && !responder.is_null()
        && (responder == target
            || (matches!(item.kind, Kind::Field(_))
                && responder == msg_send![target, currentEditor]));
    measure::flush(window);
    if matches!(item.kind, Kind::Tree(_) | Kind::TextArea) {
        let ring = pointer::document_ring(view);
        let parent: Id = if ring.is_null() {
            null_mut()
        } else {
            msg_send![ring, superlayer]
        };
        let visible = !parent.is_null();
        println!("DOCUMENT_RING {page} visible={visible}");
    }
    println!("FOCUS {page} action={} focused={focused}", item.action);
}

struct Placement {
    mode: WindowMode,
    bounds: Option<[i32; 4]>,
    visible_frame: NSRect,
    initially_visible: bool,
}

unsafe fn make_host(
    mut model: Box<dyn Application>,
    parent: Option<WindowId>,
) -> (Host, Placement) {
    crate::frame::open(&*model);
    let popup = crate::frame::popup();
    if let Some(popup) = popup {
        WINDOWS.with(|windows| {
            windows.set_popup(windows.current(), parent, popup.close_on_outside_click)
        });
    }
    model.set_reduced_motion(frames::reduced_motion());
    if model.observes_window_events() {
        model.monitors_changed(&events::monitors());
    }
    let initial_bounds = model
        .initial_window_bounds()
        .filter(|r| crate::content::valid_bounds(*r));
    let initially_visible = model.initially_visible();
    let initial_mode = model.initial_window_mode();
    let screen: Id = if initial_mode == WindowMode::Fullscreen {
        // mainScreen can follow keyboard focus. The first screen owns the
        // menu bar and defines the global coordinate origin.
        let screens: Id = msg_send![class!(NSScreen), screens];
        msg_send![screens, firstObject]
    } else {
        msg_send![class!(NSScreen), mainScreen]
    };
    let visible: NSRect = msg_send![screen, visibleFrame];
    let (w, h) = model.size();
    // A popup keeps its size, for example one that covers the whole display.
    let scale = if popup.is_some() {
        1.
    } else {
        1_f64
            .min((visible.size.width - 20.) / w as f64)
            .min((visible.size.height - 48.) / h as f64)
    };
    let rect = frame(0., 0., w as f64 * scale, h as f64 * scale);
    let alloc: Id = msg_send![pointer::window_class(popup.is_some()), alloc];
    let style = chrome::style(model.observes_window_events());
    let window: Id =
        msg_send![alloc,initWithContentRect:rect,styleMask:style,backing:2_usize,defer:false];
    let _: () = msg_send![window,setAcceptsMouseMovedEvents:true];
    let appearance: Id =
        msg_send![class!(NSAppearance),appearanceNamed:&*ns("NSAppearanceNameAqua")];
    let _: () = msg_send![window,setAppearance:appearance];
    let native = Retained::from_raw(window).expect("NSWindow");
    let _: () = msg_send![window,setReleasedWhenClosed:false];
    chrome::configure(window);
    if popup.is_none() && model.dialog_window() {
        screen_gaps::dialog_role(window);
    }
    let id = WINDOWS.with(|windows| {
        let id = windows.current();
        windows.bind_native(id, window as usize);
        id
    });
    let target = Target::new(id);
    let _: () = msg_send![window,setDelegate:&*target];
    pointer::retain_target(window, &target);
    NATIVE_WINDOW.with(|slot| *slot.borrow_mut() = Some(native));
    let target = Retained::as_ptr(&target).cast_mut().cast::<Obj>();
    let host = Host {
        clock: Default::default(),
        app: model,
        appearance_key: None,
        alternate: None,
        #[cfg(feature = "diagnostics")]
        reference: false,
        #[cfg(feature = "diagnostics")]
        force_window_theme: false,
        buttons: Default::default(),
        detached: Default::default(),
        shared: Default::default(),
        scene: None,
        root: null_mut(),
        container: null_mut(),
        cache: Vec::new(),
        ui: Ui::default(),
        window,
        target,
        fields: vec![],
        scale,
        views: Vec::new(),
        areas: Vec::new(),
        scroll: Default::default(),
        full: false,
        scheduled: false,
        generation: 0,
        created: 0,
        busy: Vec::new(),
    };
    (
        host,
        Placement {
            mode: initial_mode,
            bounds: initial_bounds,
            visible_frame: visible,
            initially_visible,
        },
    )
}

unsafe fn prepare_window(
    host: Host,
    placement: &Placement,
    enable_tray: bool,
) -> Option<(TrayConfig, String)> {
    let Placement {
        mode: initial_mode,
        bounds: initial_bounds,
        visible_frame: visible,
        ..
    } = *placement;
    let window = host.window;
    let tray = HOST.with(|slot| {
        let mut slot = slot.borrow_mut();
        let host = slot.insert(host);
        surface::open(&mut *host.app, NativeHandle::AppKit(handle(window)));
        events::start(&mut *host.app);
        crate::limits::read(&*host.app);
        chrome::sync_title(host);
        if host.app.accepts_file_drops() {
            dropping::register(window);
        }
        if !host.app.observes_window_events() {
            autoreleasepool(|_| host.render());
        }
        enable_tray
            .then(|| host.app.tray_config())
            .flatten()
            .map(|config| (config, host.app.title().to_owned()))
    });
    limits::apply();
    events::geometry(window);
    if initial_mode == WindowMode::Fullscreen {
        let window_frame: NSRect = msg_send![window, frame];
        let origin = NSPoint::new(
            visible.origin.x + (visible.size.width - window_frame.size.width) / 2.,
            visible.origin.y + (visible.size.height - window_frame.size.height) / 2.,
        );
        let _: () = msg_send![window,setFrameOrigin:origin];
        fullscreen::request(initial_mode);
    } else if let Some(bounds) = initial_bounds {
        events::place(window, bounds);
    } else if let Some(popup) = crate::frame::popup() {
        let size = HOST.with(|slot| slot.borrow().as_ref().map(|host| host.app.size()));
        if let Some(size) = size {
            chrome::position(window, popup, size);
        }
    } else {
        let _: () = msg_send![window, center];
    }
    tray
}

unsafe fn show_window(
    app: Id,
    window: Id,
    target: Id,
    placement: &Placement,
    tray: Option<(TrayConfig, String)>,
) {
    let initially_visible = placement.initially_visible;
    let hidden = tray.is_some_and(|(config, title)| tray::install(config, &title, target));
    if initially_visible && !hidden {
        if let Some(popup) = crate::frame::popup() {
            chrome::show(window, popup);
        } else {
            let _: () = msg_send![window,makeKeyAndOrderFront:null_mut::<Obj>()];
            let _: () = msg_send![app,activateIgnoringOtherApps:true];
        }
    }
    events::area(window);
}

fn open_child(model: Box<dyn Application>) {
    WINDOWS.with(|windows| {
        let parent = windows.current();
        let id = windows.insert();
        windows.scope(id, || unsafe {
            let (host, placement) = make_host(model, Some(parent));
            let (window, target) = (host.window, host.target);
            prepare_window(host, &placement, false);
            let app: Id = msg_send![class!(NSApplication), sharedApplication];
            show_window(app, window, target, &placement, None);
        });
    });
}

fn start(
    model: impl Application + 'static,
    actions: &[String],
    bench: Option<(&str, &[Scenario])>,
    fresh: Option<&dyn Fn() -> Box<dyn Application>>,
) {
    let _mtm = MainThreadMarker::new().expect("AppKit main thread");
    autoreleasepool(|_| {
        WINDOWS.with(|windows| unsafe {
            tooltips::register_delay();
            let app: Id = msg_send![class!(NSApplication), sharedApplication];
            let _: bool = msg_send![app,setActivationPolicy:0_isize];
            standard_menu(app);
            let root = windows.insert();
            windows.scope(root, || {
                run_root(app, Box::new(model), actions, bench, fresh)
            });
            windows.scope(root, events::stop);
            close_children();
            dispose_window(root);
        })
    });
}

fn run_root(
    app: Id,
    model: Box<dyn Application>,
    actions: &[String],
    bench: Option<(&str, &[Scenario])>,
    fresh: Option<&dyn Fn() -> Box<dyn Application>>,
) {
    #[cfg(not(feature = "diagnostics"))]
    let _ = (actions, bench, fresh);
    unsafe {
        let (host, placement) = make_host(model, None);
        let (window, target) = (host.window, host.target);
        #[cfg(feature = "diagnostics")]
        if !actions.is_empty() {
            for &name in ICON_NAMES {
                assert!(
                    !platform_symbol(name).is_null(),
                    "missing AppKit icon {name}"
                );
            }
            println!("native_icons={}/{}", ICON_NAMES.len(), ICON_NAMES.len());
            let mut total = 0;
            let mut controls = 0;
            let mut inputs = 0;
            let mut mismatches = 0;
            let fresh = fresh.expect("verification model");
            let _: () = msg_send![app, finishLaunching];
            let snapshots = std::env::var_os("ONBIT_SNAPSHOTS").filter(|_| {
                std::env::args_os()
                    .nth(1)
                    .is_some_and(|a| a == "--snapshots")
            });
            // An active virtual display can change size between captures.
            // Only opt-in snapshots share the catalog's fixed display and scale.
            let mut host = host;
            let pinned = snapshots.is_some() && std::env::var_os("ONBIT_MEASURE_SCREEN").is_some();
            if pinned {
                let (w, h) = host.app.size();
                let Some([x, y]) = measure::comparison_origin((w, h)) else {
                    eprintln!("no matching display fits an unscaled {w} x {h} snapshot");
                    return;
                };
                host.scale = 1.;
                events::place(window, [x, y, w, h]);
            }
            let _: () = msg_send![window,makeKeyAndOrderFront:null_mut::<Obj>()];
            if pinned && !measure::full_size(window, host.app.size()) {
                return;
            }
            HOST.with(|h| *h.borrow_mut() = Some(host));
            let focus = snapshots.is_some() && std::env::var_os("ONBIT_FOCUS").is_some();
            let reader = crate::reader_delay();
            if focus || reader.is_some() {
                let _: () = msg_send![app,activateIgnoringOtherApps:true];
                let _: () = msg_send![window,makeKeyAndOrderFront:null_mut::<Obj>()];
                pump_gallery(app, 0.35);
                let _: () = msg_send![window, makeKeyWindow];
            }
            let only = std::env::var("ONBIT_READER_ONLY").ok();
            for (page_index, action) in actions.iter().enumerate() {
                if reader.is_some()
                    && only.as_ref().is_some_and(|list| {
                        !list
                            .split(',')
                            .any(|id| action.strip_prefix("go:ui.") == Some(id))
                    })
                {
                    continue;
                }
                let mut host = HOST.with(|h| h.borrow_mut().take().unwrap());
                host.app = fresh();
                autoreleasepool(|_| {
                    host.app.scenario(action);
                    host.render();
                    #[cfg(any(feature = "svg", feature = "png"))]
                    if snapshots.is_some()
                        && host
                            .ui
                            .items
                            .iter()
                            .any(|i| matches!(&i.kind,Kind::Image(r) if r.fits_frame()))
                    {
                        let mut snapshot = host.ui.clone();
                        snapshot.resolve_snapshot_images(surface_state(host.window, host.scale).1);
                        host.mount(snapshot, false, false, false);
                    }
                });
                // The timer needs the host in its slot.
                HOST.with(|h| *h.borrow_mut() = Some(host));
                settle_slides(app);
                let mut host = HOST.with(|h| h.borrow_mut().take().unwrap());
                autoreleasepool(|_| {
                    let root = host.root;
                    for (index, (item, &view)) in host.ui.items.iter().zip(&host.views).enumerate()
                    {
                        if let Some(open) = picker_open(&host.ui, item) {
                            let ring: usize = msg_send![view, focusRingType];
                            assert_eq!(
                                ring,
                                if host.ui.painted(index).map_or(open, |paint| paint.own_ring) {
                                    1
                                } else {
                                    2
                                },
                                "picker focus ring {}",
                                item.action
                            );
                            let mask: NSRect = msg_send![view, focusRingMaskBounds];
                            let bounds: NSRect = msg_send![view, bounds];
                            assert_eq!(mask, bounds, "picker focus must cover the control");
                        }
                    }
                    assert!(host.cache.len() <= 2);
                    let hidden: bool = msg_send![root, isHidden];
                    assert!(!hidden);
                    for scene in &host.cache {
                        let hidden: bool = msg_send![scene.root, isHidden];
                        assert!(
                            hidden
                                && !scene
                                    .ui
                                    .items
                                    .iter()
                                    .any(|i| matches!(i.kind, Kind::Field(true)))
                        );
                    }
                    let _: () = msg_send![root, layoutSubtreeIfNeeded];
                    if std::env::var_os("ONBIT_A11Y").is_some() {
                        for (i, item) in host
                            .ui
                            .items
                            .iter()
                            .enumerate()
                            .filter(|(_, t)| !t.action.is_empty())
                        {
                            let view = host.views[i];
                            let child: Id = if matches!(item.kind, Kind::Tree(_) | Kind::TextArea) {
                                msg_send![view, documentView]
                            } else {
                                view
                            };
                            let child = controls::exposed(child);
                            if child.is_null() {
                                println!("AX\t{page_index}\t{}\tignored\t", item.action);
                                continue;
                            }
                            let role: *const NSString = msg_send![child, accessibilityRole];
                            let mut name: *const NSString = msg_send![child, accessibilityLabel];
                            if name.as_ref().is_none_or(|text| text.is_empty()) {
                                name = msg_send![child, accessibilityTitle];
                            }
                            println!(
                                "AX\t{page_index}\t{}\t{}\t{}",
                                item.action,
                                role.as_ref().map(|n| n.to_string()).unwrap_or_default(),
                                name.as_ref().map(|n| n.to_string()).unwrap_or_default()
                            );
                        }
                    }
                    if let Some(folder) = &snapshots {
                        let path =
                            std::path::PathBuf::from(folder).join(format!("{page_index:06}.png"));
                        if focus {
                            focus_preview(&host, action, 0);
                        }
                        // View bitmap caching omits AppKit's separate keyboard focus overlay.
                        // Opt in to a capture of just our own composited window.
                        if std::env::var("ONBIT_FOCUS").as_deref() == Ok("window") {
                            pump_gallery(app, 0.18);
                            let number: isize = msg_send![window, windowNumber];
                            let key: bool = msg_send![window, isKeyWindow];
                            if number <= 0 || !key {
                                eprintln!(
                                    "Capture stopped: gallery lost keyboard focus at {action}"
                                );
                                std::process::exit(2);
                            }
                            let status = std::process::Command::new("/usr/sbin/screencapture")
                                .args(["-x", "-o", "-l", &number.to_string()])
                                .arg(&path)
                                .status();
                            if !status.is_ok_and(|result| result.success()) {
                                eprintln!("Could not capture the gallery window at {action}");
                                std::process::exit(2);
                            }
                            println!("SNAPSHOT {} {action}", path.display());
                            let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
                            return;
                        }
                        let bounds: NSRect = msg_send![root, bounds];
                        let bitmap: Id =
                            msg_send![root,bitmapImageRepForCachingDisplayInRect:bounds];
                        assert!(!bitmap.is_null());
                        let _: () =
                            msg_send![root,cacheDisplayInRect:bounds,toBitmapImageRep:bitmap];
                        let options: Id = msg_send![class!(NSDictionary), dictionary];
                        let data: Id =
                            msg_send![bitmap,representationUsingType:4_usize,properties:options];
                        let ok: bool = msg_send![data,writeToFile:&*ns(&path.to_string_lossy()),atomically:true];
                        assert!(ok);
                        println!("SNAPSHOT {} {action}", path.display());
                        if focus {
                            let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
                            return;
                        }
                    }
                    let mut n = 0;
                    let documents = host.areas.iter().map(|area| area.document);
                    for parent in std::iter::once(root).chain(documents) {
                        n += rows::item_count(parent);
                    }
                    n -= host.areas.len();
                    assert_eq!(n, host.ui.items.len(), "{action}");
                    total += n;
                    for (i, item) in host.ui.items.iter().enumerate() {
                        if let Kind::Icon(name, _) = &item.kind {
                            let child = host.views[i];
                            let image: Id = msg_send![child, image];
                            assert!(!image.is_null(), "{action} icon {name}");
                        }
                        if item.action.is_empty()
                            || matches!(item.kind, Kind::TextArea | Kind::Tree(_))
                        {
                            continue;
                        }
                        let child = host.views[i];
                        let tag: isize = msg_send![child, tag];
                        let target: Id = msg_send![child, target];
                        let identifier: *const NSString = msg_send![child, accessibilityIdentifier];
                        assert_eq!(tag, i as isize);
                        assert_eq!(target, host.target);
                        assert!(!identifier.is_null());
                        assert_eq!((*identifier).to_string(), item.action);
                        if matches!(item.kind, Kind::Btn(_)) {
                            let button = controls::exposed(child);
                            assert!(!button.is_null(), "{action} button {}", item.action);
                            let key: *const NSString = msg_send![button, accessibilityIdentifier];
                            assert_eq!(key.as_ref().unwrap().to_string(), item.action);
                        }
                        if let Kind::Calendar(date) = item.kind {
                            assert_eq!(calendar::value(child), Some(date));
                        }
                        if let Kind::Radio { on, .. } | Kind::Switch(on) = item.kind {
                            let state: isize = msg_send![child, state];
                            assert_eq!(state, isize::from(on));
                            let role: *const NSString = msg_send![child, accessibilityRole];
                            assert!(!role.is_null());
                            if matches!(item.kind, Kind::Radio { .. }) {
                                assert_eq!((*role).to_string(), "AXRadioButton");
                            }
                        }
                        controls += 1;
                    }
                    let original: Vec<_> = host
                        .fields
                        .iter()
                        .map(|(key, field, multiline)| {
                            let value = host.app.value(key).to_owned();
                            let sample = if *multiline {
                                "한글 입력\n둘째 줄"
                            } else {
                                "한글 입력"
                            };
                            if *multiline {
                                editing::set_text(*field, sample);
                            } else {
                                let _: () = msg_send![*field,setStringValue:&*ns(sample)];
                            }
                            (key.clone(), value, sample)
                        })
                        .collect();
                    host.commit_fields();
                    for (key, value, sample) in original {
                        assert_eq!(host.app.value(&key), sample, "{action} {key}");
                        host.app.edit(&key, value);
                        inputs += 1;
                    }
                });
                if let Some(delay) = reader {
                    for ordinal in crate::reader_targets(&host.ui) {
                        println!("READER {} {action} {ordinal}", crate::reader_stamp());
                        focus_preview(&host, action, ordinal);
                        HOST.with(|h| *h.borrow_mut() = Some(host));
                        pump_gallery(app, f64::from(delay) / 1000.);
                        host = HOST.with(|h| h.borrow_mut().take().unwrap());
                    }
                    HOST.with(|h| *h.borrow_mut() = Some(host));
                    continue;
                }
                let baseline = host.ui.items.clone();
                HOST.with(|h| *h.borrow_mut() = Some(host));
                if snapshots.is_some() {
                    continue;
                }
                for (index, item) in baseline
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| !i.action.is_empty() && !matches!(i.kind, Kind::TextArea))
                {
                    autoreleasepool(|_| {
                        let mut expected = fresh();
                        expected.scenario(action);
                        HOST.with(|slot| {
                            let mut holder = slot.borrow_mut();
                            let h = holder.as_mut().unwrap();
                            h.scroll = Default::default();
                            h.scroll.verification = Some(Vec::new());
                            h.app = fresh();
                            h.app.scenario(action);
                            h.render();
                        });
                        settle_slides(app);
                        measure::flush(window);
                        let (sender, target, before, initial) = HOST.with(|slot| {
                            let mut holder = slot.borrow_mut();
                            let h = holder.as_mut().unwrap();
                            let initial = h.scroll.verification.replace(Vec::new()).unwrap();
                            verification_ui(&mut *expected, &initial, &h.ui, h.app.size());
                            let view = h.views[index];
                            if matches!(item.kind, Kind::Field(_)) {
                                let _: () = msg_send![view,setStringValue:&*ns("한글 입력")];
                                expected.edit(&item.action, "한글 입력".into());
                            }
                            if let Kind::Calendar(date) = item.kind {
                                let next = crate::adjacent_calendar_date(date);
                                calendar::set(view, next);
                                expected.edit(&item.action, next.to_string());
                            }
                            if let Kind::Range(range) = item.kind {
                                let sample = range.sample(expected.value(&item.action));
                                let _: () = msg_send![view,setIntValue:sample];
                                expected.edit(&item.action, sample.to_string());
                            }
                            for (key, field, multiline) in &h.fields {
                                if *multiline && matches!(item.kind, Kind::Btn(Button::Primary)) {
                                    let sample = "한글 입력\n둘째 줄";
                                    editing::set_text(*field, sample);
                                    expected.edit(key, sample.into());
                                }
                            }
                            (view, h.target, h.generation, initial)
                        });
                        let tree = if let Kind::Tree(model) = &item.kind {
                            let outline: Id = msg_send![sender, documentView];
                            let selected: isize = msg_send![outline, selectedRow];
                            let count: isize = msg_send![outline, numberOfRows];
                            if count == 0 || (count == 1 && selected == 0) {
                                return;
                            }
                            let row = if selected == 0 { count - 1 } else { 0 };
                            let root = if row == 0 {
                                model.roots.first()
                            } else {
                                model.roots.last()
                            }
                            .unwrap();
                            let last: Id = msg_send![outline,itemAtRow:row];
                            let key: *const NSString = msg_send![last,objectAtIndex:0_usize];
                            let key = (*key).to_string();
                            if row == 0 {
                                assert_eq!(key, root.key);
                            }
                            expected
                                .dispatch(&item.event().with(onbit_core::Input::Tree(key, None)));
                            Some((outline, row))
                        } else {
                            expected.dispatch(&item.event());
                            None
                        };
                        measure::flush(window);
                        let start = std::time::Instant::now();
                        let ok: bool = if let Some((outline, row)) = tree {
                            let indexes: Id =
                                msg_send![class!(NSIndexSet),indexSetWithIndex:row as usize];
                            let _: () = msg_send![outline,selectRowIndexes:indexes, byExtendingSelection:false];
                            true
                        } else {
                            msg_send![sender,sendAction:sel!(activate:),to:target]
                        };
                        measure::flush(window);
                        let elapsed = start.elapsed().as_secs_f64() * 1000.;
                        // Count the delivery before the transition renders again.
                        let generation =
                            HOST.with(|slot| slot.borrow().as_ref().unwrap().generation);
                        assert!(ok && generation == before + 1, "{action} {index} delivery");
                        settle_slides(app);
                        HOST.with(|slot| {
                            let holder = slot.borrow();
                            let h = holder.as_ref().unwrap();
                            let steps = h.scroll.verification.as_deref().unwrap();
                            let wanted = verification_ui(&mut *expected, steps, &h.ui, h.app.size());
                            if h.ui.items != wanted.items {
                                let at = h.ui.items.iter().zip(&wanted.items)
                                    .position(|(seen, expected)| seen != expected)
                                    .unwrap_or(h.ui.items.len().min(wanted.items.len()));
                                // Each action starts from a fresh application. Keep
                                // checking independent actions after a mismatch.
                                mismatches += 1;
                                eprintln!(
                                    "{action} {index} output {}, first difference at {at}, mounted {} {:?}, expected {} {:?}, initial {initial:?}, updates {steps:?}",
                                    item.action, h.ui.items.len(), h.ui.items.get(at),
                                    wanted.items.len(), wanted.items.get(at)
                                );
                            }
                            if matches!(item.kind, Kind::Field(_)) {
                                assert_eq!(h.app.value(&item.action), expected.value(&item.action));
                            }
                        });
                        if action.contains("ui.") {
                            println!("TIME {action} {index} {elapsed:.4} {}", item.event());
                        }
                    });
                }
                // Verification drives target/action directly instead of running
                // NSApplication.run. Let AppKit retire detached views and service
                // the main queue between pages, outside every measured interval.
                autoreleasepool(|_| pump_gallery(app, 0.01));
            }
            if mismatches > 0 {
                eprintln!("AppKit verification failed with {mismatches} output mismatches");
                std::process::exit(2);
            }
            println!(
                "AppKit screens={} views={total} controls={controls} inputs={inputs}",
                actions.len()
            );
            return;
        }
        let tray = prepare_window(host, &placement, true);
        #[cfg(feature = "diagnostics")]
        if let Some((field, sets)) = bench {
            let _: () = msg_send![app, finishLaunching];
            let _: () = msg_send![window,makeKeyAndOrderFront:null_mut::<Obj>()];
            measure::measure(window, field, sets);
            return;
        }
        show_window(app, window, target, &placement, tray);
        let previous_delegate: Option<Retained<Obj>> = msg_send![app, delegate];
        let _: () = msg_send![app,setDelegate:target];
        let _: () = msg_send![app, run];
        let _: () = msg_send![app,setDelegate:previous_delegate.as_deref()];
        tray::remove();
    }
}

#[test]
fn system_contrast_names_resolve_to_appkit_appearances() {
    unsafe {
        for name in [
            NSAppearanceNameAccessibilityHighContrastAqua,
            NSAppearanceNameAccessibilityHighContrastDarkAqua,
        ] {
            let appearance: Id = msg_send![class!(NSAppearance),appearanceNamed:name];
            assert!(!appearance.is_null());
        }
    }
}

#[test]
fn a_surface_follows_the_top_edge_and_stays_below_later_controls() {
    autoreleasepool(|_| unsafe {
        let root = make(class!(NSView), frame(0., 0., 400., 300.));
        let surface = make(class!(NSView), frame(0., 0., 0., 0.));
        let button = make(class!(NSButton), frame(20., 230., 80., 40.));
        let _: () = msg_send![root, addSubview: surface];
        let _: () = msg_send![root, addSubview: button];

        place_surface(surface, [10, 20, 200, 100], 300);
        let placed: NSRect = msg_send![surface, frame];
        assert_eq!(placed, frame(10., 180., 200., 100.));
        let hit = |x, y| -> Id { msg_send![root, hitTest: NSPoint::new(x, y)] };
        assert_eq!(hit(30., 250.), button);
        assert_eq!(hit(150., 200.), surface);

        place_surface(surface, [10, 20, 0, 100], 300);
        let hidden: bool = msg_send![surface, isHidden];
        assert!(hidden);
        assert_eq!(hit(150., 200.), root);
    });
}

#[test]
fn a_panel_over_a_button_leaves_it_the_click_unless_it_blocks() {
    autoreleasepool(|_| unsafe {
        let root = make(class!(NSView), frame(0., 0., 200., 100.));
        let button = make(class!(NSButton), frame(20., 20., 80., 40.));
        let drawn = make(panel_class(false), frame(0., 0., 200., 100.));
        let _: () = msg_send![root, addSubview: button];
        let _: () = msg_send![root, addSubview: drawn];
        let hit = |x, y| -> Id { msg_send![root, hitTest: NSPoint::new(x, y)] };
        assert_eq!(hit(60., 40.), button);
        assert_eq!(hit(150., 80.), root);

        let blocking = make(panel_class(true), frame(0., 0., 200., 100.));
        let _: () = msg_send![root, addSubview: blocking];
        assert_eq!(hit(60., 40.), blocking);
    });
}

#[cfg(test)]
mod indicator_edge_tests {
    use super::*;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPathContainsPoint(
            path: *const std::ffi::c_void,
            transform: *const std::ffi::c_void,
            point: NSPoint,
            even_odd: bool,
        ) -> bool;
    }

    #[test]
    fn the_edge_of_an_indicator_is_a_band_that_leaves_its_middle_empty() {
        // A radio button and a check box.
        for radius in [7., 4.] {
            unsafe {
                let path = edge_band(frame(0., 0., 14., 14.), radius);
                let inside =
                    |x, y| CGPathContainsPoint(path, std::ptr::null(), NSPoint::new(x, y), false);
                assert!(!inside(7., 7.) && !inside(3., 7.), "the middle is shaded");
                assert!(inside(0., 7.) && inside(14., 7.), "no edge");
                CGPathRelease(path);
            }
        }
    }
}

#[cfg(test)]
mod update_tests;

#[cfg(test)]
use layer_tests::layer_pixels;
#[cfg(test)]
mod layer_tests {
    use super::*;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGContextScaleCTM(context: Id, x: f64, y: f64);
        fn CGContextTranslateCTM(context: Id, x: f64, y: f64);
    }

    // Read the layer's actual content. cacheDisplayInRect: can bypass the
    // backing store and call drawRect: again, hiding a stale or blank layer.
    pub(super) unsafe fn layer_pixels(layer: Id, zoom: f64) -> Vec<u8> {
        let bounds: NSRect = msg_send![layer, bounds];
        let w = (bounds.size.width * zoom) as usize;
        let h = (bounds.size.height * zoom) as usize;
        let mut bytes = vec![0u8; 4 * w * h];
        let space: Id = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let space: *mut std::ffi::c_void = msg_send![space, CGColorSpace];
        let raw: Id =
            button_title::CGBitmapContextCreate(bytes.as_mut_ptr(), w, h, 8, 4 * w, space, 0x2002)
                .cast();
        let context = Retained::from_raw(raw).unwrap();
        // AppKit paints these views in a flipped coordinate system.
        CGContextTranslateCTM(raw, 0., h as f64);
        CGContextScaleCTM(raw, zoom, -zoom);
        let _: () = msg_send![layer,renderInContext:raw];
        drop(context);
        bytes
    }
}
