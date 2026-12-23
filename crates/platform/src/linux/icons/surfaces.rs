use super::*;
use std::{cell::Cell, collections::VecDeque, rc::Rc};

const CONTENT: &CStr = c"onbit-icon-content";
const BUDGET: usize = 8 * 1024 * 1024;

#[repr(C)]
struct Rgba {
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_icon_theme_lookup_icon_for_scale(
        theme: Ptr,
        name: Str,
        size: i32,
        scale: i32,
        flags: u32,
    ) -> Ptr;
    fn gtk_icon_info_load_symbolic(
        info: Ptr,
        foreground: *const Rgba,
        success: *const Rgba,
        warning: *const Rgba,
        error_color: *const Rgba,
        symbolic: *mut i32,
        error: *mut Ptr,
    ) -> Ptr;
    fn gtk_widget_get_scale_factor(widget: Ptr) -> i32;
    fn gtk_widget_get_allocated_width(widget: Ptr) -> i32;
    fn gtk_widget_get_allocated_height(widget: Ptr) -> i32;
    fn gtk_widget_queue_draw(widget: Ptr);
    fn gtk_image_new() -> Ptr;
    fn gtk_image_set_from_icon_name(image: Ptr, name: Str, size: i32);
}
#[link(name = "gdk_pixbuf-2.0")]
unsafe extern "C" {
    fn gdk_pixbuf_copy(pixbuf: Ptr) -> Ptr;
    fn gdk_pixbuf_get_n_channels(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_get_pixels_with_length(pixbuf: Ptr, length: *mut u32) -> *mut u8;
    fn gdk_pixbuf_get_width(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_get_rowstride(pixbuf: Ptr) -> i32;
}

// Some themes intentionally dim unstarred icons. Rating conveys state with
// the supplied color. Preserve the native shape and antialiasing.
fn restore_alpha(bytes: &mut [u8]) {
    let Some(peak) = bytes.iter().skip(3).step_by(4).copied().max() else {
        return;
    };
    if peak == 0 || peak == 255 {
        return;
    }
    for a in bytes.iter_mut().skip(3).step_by(4) {
        *a = (u16::from(*a) * 255 / u16::from(peak)) as u8;
    }
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_cairo_surface_create_from_pixbuf(pixbuf: Ptr, scale: i32, window: Ptr) -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_idle_add(callback: unsafe extern "C" fn(Ptr) -> i32, data: Ptr) -> u32;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_set_data(object: Ptr, key: Str, data: Ptr);
    fn g_signal_handler_is_connected(instance: Ptr, handler: std::ffi::c_ulong) -> i32;
    fn g_signal_handler_disconnect(instance: Ptr, handler: std::ffi::c_ulong);
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_surface_status(surface: Ptr) -> i32;
    fn cairo_surface_destroy(surface: Ptr);
    fn cairo_image_surface_get_width(surface: Ptr) -> i32;
    fn cairo_image_surface_get_height(surface: Ptr) -> i32;
    fn cairo_set_source_surface(cr: Ptr, surface: Ptr, x: f64, y: f64);
    fn cairo_paint(cr: Ptr);
    fn cairo_image_surface_create(format: i32, width: i32, height: i32) -> Ptr;
    fn cairo_surface_set_device_scale(surface: Ptr, x: f64, y: f64);
    fn cairo_create(surface: Ptr) -> Ptr;
    fn cairo_destroy(cr: Ptr);
    fn cairo_scale(cr: Ptr, x: f64, y: f64);
    fn cairo_set_source_rgba(cr: Ptr, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_line_width(cr: Ptr, width: f64);
    fn cairo_arc(cr: Ptr, x: f64, y: f64, radius: f64, start: f64, end: f64);
    fn cairo_rectangle(cr: Ptr, x: f64, y: f64, width: f64, height: f64);
    fn cairo_close_path(cr: Ptr);
    fn cairo_move_to(cr: Ptr, x: f64, y: f64);
    fn cairo_line_to(cr: Ptr, x: f64, y: f64);
    fn cairo_stroke(cr: Ptr);
    fn cairo_fill(cr: Ptr);
    fn cairo_set_operator(cr: Ptr, op: i32);
    fn cairo_save(cr: Ptr);
    fn cairo_restore(cr: Ptr);
}

#[derive(Debug, Eq, Hash, PartialEq, Clone)]
struct Key {
    name: String,
    size: i32,
    scale: i32,
    color: u32,
}

struct Surface {
    native: Ptr,
    pixel_width: i32,
    pixel_height: i32,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { cairo_surface_destroy(self.native) };
    }
}

struct Content {
    key: Key,
    #[cfg(feature = "diagnostics")]
    resolved: String,
    generation: usize,
    surface: Rc<Surface>,
}

struct Invalidation {
    window: WindowId,
    dirty: Cell<bool>,
}

pub(in super::super) struct Cache {
    window: Ptr,
    theme: Ptr,
    signals: [std::ffi::c_ulong; 2],
    dirty: Box<Invalidation>,
    generation: usize,
    entries: HashMap<Key, (String, Rc<Surface>)>,
    oldest: VecDeque<Key>,
    bytes: usize,
    pub(in super::super) legacy: bool,
    pub(in super::super) hits: usize,
    pub(in super::super) misses: usize,
}

pub(in super::super) fn legacy() -> bool {
    cfg!(feature = "diagnostics")
        && (std::env::var_os("ONBIT_DIAGNOSTIC_GTK_RECREATE").is_some()
            || std::env::var_os("ONBIT_DIAGNOSTIC_GTK_LAZY_ICONS").is_some())
}

impl Cache {
    pub(in super::super) unsafe fn new(window: Ptr) -> Self {
        let theme = g_object_ref(gtk_icon_theme_get_default());
        let dirty = Box::new(Invalidation {
            window: WINDOWS.with(Windows::current),
            dirty: Cell::new(false),
        });
        let data = std::ptr::from_ref(dirty.as_ref()).cast_mut().cast();
        let signals = [
            g_signal_connect_data(
                theme,
                c"changed".as_ptr(),
                theme_changed as *const c_void,
                data,
                null_mut(),
                0,
            ),
            g_signal_connect_data(
                window,
                c"notify::scale-factor".as_ptr(),
                scale_changed as *const c_void,
                data,
                null_mut(),
                0,
            ),
        ];
        Self {
            window: g_object_ref(window),
            theme,
            signals,
            dirty,
            generation: 0,
            entries: HashMap::new(),
            oldest: VecDeque::new(),
            bytes: 0,
            legacy: legacy(),
            hits: 0,
            misses: 0,
        }
    }

    pub(in super::super) fn begin_render(&mut self) {
        if self.dirty.dirty.replace(false) {
            self.entries.clear();
            self.oldest.clear();
            self.bytes = 0;
            self.generation += 1;
        }
        self.hits = 0;
        self.misses = 0;
    }

    pub(in super::super) unsafe fn create_widget(&self) -> Ptr {
        let widget = gtk_image_new();
        // The allocated rectangle is supplied by the layout. Swapping a glyph
        // only invalidates that rectangle and leaves the GTK layout untouched.
        if !self.legacy {
            g_signal_connect_data(
                widget,
                c"draw".as_ptr(),
                draw_icon as *const c_void,
                null_mut(),
                null_mut(),
                0,
            );
        }
        widget
    }

    pub(in super::super) unsafe fn set_icon(
        &mut self,
        image: Ptr,
        name: &str,
        size: i32,
        style: Style,
    ) -> bool {
        if self.legacy {
            set_deferred(image, name, size);
            return false;
        }

        let size = size.max(1);
        let scale = gtk_widget_get_scale_factor(self.window).max(1);
        let color = style.rgb();
        let native = get_content(image);
        if native.is_some_and(|current| {
            current.key.name == name
                && current.key.size == size
                && current.key.scale == scale
                && current.key.color == color
                && current.generation == self.generation
        }) {
            return true;
        }

        let key = Key {
            name: name.into(),
            size,
            scale,
            color,
        };
        let (_resolved, surface) = if let Some((resolved, surface)) = self.entries.get(&key) {
            self.hits += 1;
            (resolved.clone(), Rc::clone(surface))
        } else {
            self.misses += 1;
            let mut resolved = resolve(name);
            let rendered = exact_symbolic(name)
                .filter(|s| gtk_icon_theme_has_icon(self.theme, c(s).as_ptr()) != 0)
                .and_then(|symbol| load(self.theme, symbol, size, scale, color))
                .or_else(|| custom_icon(name, size, scale, color))
                .or_else(|| load(self.theme, resolved, size, scale, color))
                .or_else(|| {
                    resolved = MISSING;
                    load(self.theme, resolved, size, scale, color)
                });
            let Some(surface) = rendered.map(Rc::new) else {
                g_object_set_data_full(image, CONTENT.as_ptr(), null_mut(), free_content);
                set_deferred(image, name, size);
                return false;
            };
            let resolved = resolved.to_owned();
            let bytes = bytes(&surface);
            if bytes <= BUDGET {
                while self.bytes + bytes > BUDGET || self.entries.len() >= 256 {
                    let oldest = self.oldest.pop_front().expect("cached icon entry");
                    let (_, old) = self.entries.remove(&oldest).expect("cached icon surface");
                    self.bytes -= self::bytes(&old);
                }
                self.entries
                    .insert(key.clone(), (resolved.clone(), Rc::clone(&surface)));
                self.oldest.push_back(key.clone());
                self.bytes += bytes;
            }
            (resolved, surface)
        };

        let content = Content {
            key,
            #[cfg(feature = "diagnostics")]
            resolved: _resolved,
            generation: self.generation,
            surface,
        };
        g_object_set_data_full(
            image,
            CONTENT.as_ptr(),
            Box::into_raw(Box::new(content)).cast(),
            free_content,
        );
        gtk_widget_queue_draw(image);
        true
    }
}

impl Drop for Cache {
    fn drop(&mut self) {
        unsafe {
            // GtkWidget::destroy can disconnect the scale callback before the
            // main loop returns. Both objects remain referenced until here.
            for (object, id) in [self.theme, self.window].into_iter().zip(self.signals) {
                if id != 0 && g_signal_handler_is_connected(object, id) != 0 {
                    g_signal_handler_disconnect(object, id);
                }
                g_object_unref(object);
            }
        }
    }
}

fn bytes(surface: &Surface) -> usize {
    surface.pixel_width as usize * surface.pixel_height as usize * 4
}

// Only names whose standard symbolic shape expresses the requested icon belong
// here. Generic substitutes such as a plain check for a circled check do not.
fn exact_symbolic(name: &str) -> Option<&'static str> {
    match Icon::from_name(name)? {
        Icon::PieChart => Some("chart-pie-symbolic"),
        Icon::More => Some("view-more-horizontal-symbolic"),
        Icon::Archive => Some("package-x-generic-symbolic"),
        Icon::Play => Some("media-playback-start-symbolic"),
        Icon::RemoteFolder => Some("folder-remote-symbolic"),
        Icon::Sort => Some("view-sort-ascending-symbolic"),
        Icon::Laptop => Some("computer-laptop-symbolic"),
        Icon::Sparkles => Some("sparkles-symbolic"),
        Icon::CreditCard => Some("credit-card-symbolic"),
        Icon::Bolt => Some("lightning-symbolic"),
        Icon::FolderRemove => Some("folder-remove-symbolic"),
        Icon::OpenExternal => Some("open-in-new-window-symbolic"),
        Icon::PhotoCollection => Some("view-collection-symbolic"),
        Icon::Copy => Some("edit-copy-symbolic"),
        Icon::Grid => Some("view-grid-symbolic"),
        Icon::SplitView => Some("view-dual-symbolic"),
        Icon::Sidebar => Some("sidebar-show-symbolic"),
        _ => None,
    }
}

unsafe fn custom_icon(name: &str, size: i32, scale: i32, color: u32) -> Option<Surface> {
    let icon = Icon::from_name(name)?;
    if !matches!(
        icon,
        Icon::Info
            | Icon::DesktopComputer
            | Icon::CheckCircle
            | Icon::CheckCircleFilled
            | Icon::Folder
            | Icon::FolderFilled
            | Icon::FolderRemove
            | Icon::Person
            | Icon::PersonFilled
            | Icon::Terminal
            | Icon::TerminalFilled
            | Icon::Activity
            | Icon::Waveform
            | Icon::CloudDownload
            | Icon::CreditCard
            | Icon::Cursor
            | Icon::VerifiedPerson
            | Icon::PhotoCollection
            | Icon::FindInDocument
            | Icon::Play
            | Icon::More
            | Icon::Download
            | Icon::Swap
            | Icon::Sort
            | Icon::OpenExternal
            | Icon::Tray
            | Icon::LockShield
            | Icon::RichDocument
            | Icon::TextDocument
            | Icon::Archive
            | Icon::Copy
            | Icon::History
            | Icon::MiniComputer
            | Icon::Laptop
            | Icon::Bolt
            | Icon::PieChart
            | Icon::Globe
            | Icon::RemoteFolder
            | Icon::Stack
            | Icon::Table
            | Icon::Sparkles
            | Icon::SplitView
            | Icon::Sidebar
            | Icon::Grid
            | Icon::Link
            | Icon::Edit
    ) {
        return None;
    }
    let pixels = size.checked_mul(scale)?;
    let native = cairo_image_surface_create(0, pixels, pixels);
    if native.is_null() {
        return None;
    }
    if cairo_surface_status(native) != 0 {
        cairo_surface_destroy(native);
        return None;
    }
    cairo_surface_set_device_scale(native, scale as f64, scale as f64);
    let cr = cairo_create(native);
    cairo_scale(cr, size as f64 / 24., size as f64 / 24.);
    let channel = |shift: u32| f64::from((color >> shift) as u8) / 255.;
    cairo_set_source_rgba(cr, channel(16), channel(8), channel(0), 1.);
    cairo_set_line_width(cr, 1.95);
    let line = |points: &[(f64, f64)]| {
        cairo_move_to(cr, points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            cairo_line_to(cr, x, y);
        }
        cairo_stroke(cr);
    };
    let circle = |x, y, r, fill| {
        cairo_arc(cr, x, y, r, 0., std::f64::consts::TAU);
        if fill {
            cairo_fill(cr)
        } else {
            cairo_stroke(cr)
        }
    };
    let rect = |x, y, w, h, fill| {
        cairo_rectangle(cr, x, y, w, h);
        if fill {
            cairo_fill(cr)
        } else {
            cairo_stroke(cr)
        }
    };
    let check = || line(&[(7.5, 12.), (10.5, 15.), (16.5, 9.)]);
    let document = || {
        line(&[
            (6., 3.),
            (15., 3.),
            (19., 7.),
            (19., 21.),
            (6., 21.),
            (6., 3.),
        ]);
        line(&[(15., 3.), (15., 7.), (19., 7.)]);
    };
    match icon {
        Icon::CheckCircle | Icon::CheckCircleFilled => {
            let filled = icon == Icon::CheckCircleFilled;
            circle(12., 12., 9., filled);
            if filled {
                cairo_set_operator(cr, 0);
            }
            check();
        }
        Icon::Folder | Icon::FolderFilled | Icon::FolderRemove => {
            cairo_move_to(cr, 3., 6.);
            for (x, y) in [(9., 6.), (11., 8.), (21., 8.), (21., 19.), (3., 19.)] {
                cairo_line_to(cr, x, y);
            }
            cairo_close_path(cr);
            if icon == Icon::FolderFilled {
                cairo_fill(cr);
            } else {
                cairo_stroke(cr);
            }
            if icon == Icon::FolderRemove {
                line(&[(14., 14.), (19., 14.)]);
            }
        }
        Icon::Person | Icon::PersonFilled | Icon::VerifiedPerson => {
            let filled = icon == Icon::PersonFilled;
            circle(12., 12., 9., filled);
            if filled {
                cairo_set_operator(cr, 0);
            }
            circle(12., 9., 3., false);
            cairo_arc(cr, 12., 18., 5., std::f64::consts::PI, 0.);
            cairo_stroke(cr);
            if icon == Icon::VerifiedPerson {
                line(&[
                    (16., 15.),
                    (18., 14.),
                    (21., 15.),
                    (21., 18.),
                    (18., 21.),
                    (15., 18.),
                    (16., 15.),
                ]);
                line(&[(17., 17.), (18., 18.), (20., 16.)]);
            }
        }
        Icon::Terminal | Icon::TerminalFilled => {
            let filled = icon == Icon::TerminalFilled;
            rect(3., 4., 18., 16., filled);
            if filled {
                cairo_set_operator(cr, 0);
            }
            line(&[(6., 9.), (9., 12.), (6., 15.)]);
            line(&[(11., 16.), (17., 16.)]);
        }
        Icon::Activity => line(&[
            (2., 12.),
            (6., 12.),
            (8., 7.),
            (11., 18.),
            (14., 5.),
            (17., 12.),
            (22., 12.),
        ]),
        Icon::Waveform => {
            for (x, y) in [
                (4., 9.),
                (7., 6.),
                (10., 3.),
                (13., 7.),
                (16., 5.),
                (19., 9.),
            ] {
                line(&[(x, y), (x, 24. - y)]);
            }
        }
        Icon::CloudDownload => {
            line(&[
                (5., 16.),
                (3., 14.),
                (3., 11.),
                (5., 9.),
                (8., 9.),
                (10., 6.),
                (14., 6.),
                (17., 9.),
                (19., 9.),
                (21., 11.),
                (21., 14.),
                (19., 16.),
            ]);
            line(&[(12., 11.), (12., 21.), (9., 18.)]);
            line(&[(12., 21.), (15., 18.)]);
        }
        Icon::CreditCard => {
            rect(3., 6., 18., 12., false);
            line(&[(3., 10.), (21., 10.)]);
            line(&[(6., 15.), (10., 15.)]);
        }
        Icon::Cursor => {
            line(&[
                (5., 3.),
                (5., 18.),
                (9., 14.),
                (12., 20.),
                (15., 19.),
                (12., 13.),
                (18., 13.),
                (5., 3.),
            ]);
        }
        Icon::PhotoCollection => {
            rect(5., 5., 16., 14., false);
            line(&[(3., 8.), (3., 21.), (18., 21.)]);
            circle(16., 9., 1.2, true);
            line(&[(6., 17.), (10., 12.), (13., 15.), (15., 13.), (20., 18.)]);
        }
        Icon::FindInDocument => {
            document();
            circle(14., 15., 3., false);
            line(&[(16., 17.), (20., 21.)]);
        }
        Icon::Play => {
            circle(12., 12., 9., false);
            line(&[(10., 8.), (16., 12.), (10., 16.), (10., 8.)]);
        }
        Icon::More => {
            circle(12., 12., 9., false);
            for x in [8., 12., 16.] {
                circle(x, 12., 0.8, true);
            }
        }
        Icon::Download => {
            circle(12., 12., 9., false);
            line(&[(12., 6.), (12., 16.), (9., 13.)]);
            line(&[(12., 16.), (15., 13.)]);
        }
        Icon::Swap => {
            line(&[(3., 8.), (20., 8.), (17., 5.)]);
            line(&[(20., 8.), (17., 11.)]);
            line(&[(21., 16.), (4., 16.), (7., 13.)]);
            line(&[(4., 16.), (7., 19.)]);
        }
        Icon::Sort => {
            line(&[(8., 20.), (8., 4.), (5., 7.)]);
            line(&[(8., 4.), (11., 7.)]);
            line(&[(16., 4.), (16., 20.), (13., 17.)]);
            line(&[(16., 20.), (19., 17.)]);
        }
        Icon::OpenExternal => {
            line(&[(19., 13.), (19., 20.), (4., 20.), (4., 5.), (11., 5.)]);
            line(&[(12., 12.), (20., 4.), (14., 4.)]);
            line(&[(20., 4.), (20., 10.)]);
        }
        Icon::Tray => {
            line(&[
                (3., 13.),
                (6., 6.),
                (18., 6.),
                (21., 13.),
                (21., 19.),
                (3., 19.),
                (3., 13.),
                (8., 13.),
                (10., 16.),
                (14., 16.),
                (16., 13.),
                (21., 13.),
            ]);
        }
        Icon::LockShield => {
            line(&[
                (12., 3.),
                (20., 6.),
                (20., 13.),
                (18., 17.),
                (12., 21.),
                (6., 17.),
                (4., 13.),
                (4., 6.),
                (12., 3.),
            ]);
            rect(9., 11., 6., 5., false);
            cairo_arc(cr, 12., 11., 2., std::f64::consts::PI, 0.);
            cairo_stroke(cr);
        }
        Icon::RichDocument | Icon::TextDocument | Icon::Archive | Icon::Copy => {
            document();
            match icon {
                Icon::Copy => line(&[(4., 18.), (3., 18.), (3., 2.), (13., 2.)]),
                Icon::Archive => {
                    for y in [8., 11., 14., 17.] {
                        rect(11., y, 2., 1., true);
                    }
                }
                Icon::RichDocument => {
                    line(&[(8., 11.), (16., 11.)]);
                    line(&[(8., 14.), (14., 14.)]);
                    rect(8., 16., 4., 2., true);
                }
                _ => {
                    for y in [11., 14., 17.] {
                        line(&[(8., y), (16., y)]);
                    }
                }
            }
        }
        Icon::DesktopComputer => {
            rect(2., 5., 13., 11., false);
            line(&[(8.5, 16.), (8.5, 20.)]);
            line(&[(5., 20.), (12., 20.)]);
            rect(18., 4., 4., 16., false);
            circle(20., 7., 0.8, true);
        }
        Icon::Info => {
            circle(12., 12., 9., false);
            circle(12., 8., 1.2, true);
            line(&[(10., 11.), (12., 11.), (12., 17.)]);
            line(&[(10., 17.), (14., 17.)]);
        }
        Icon::History => {
            circle(12., 12., 8., false);
            line(&[(12., 7.), (12., 12.), (16., 14.)]);
            line(&[(3., 4.), (3., 9.), (8., 9.)]);
        }
        Icon::MiniComputer => {
            rect(4., 9., 16., 7., false);
            line(&[(6., 18.), (18., 18.)]);
            circle(17., 12.5, 0.7, true);
        }
        Icon::Laptop => {
            rect(5., 4., 14., 12., false);
            line(&[(3., 18.), (21., 18.), (20., 20.), (4., 20.), (3., 18.)]);
        }
        Icon::Bolt => line(&[
            (14., 3.),
            (5., 13.),
            (11., 13.),
            (10., 21.),
            (19., 10.),
            (13., 10.),
            (14., 3.),
        ]),
        Icon::PieChart => {
            circle(12., 12., 9., false);
            line(&[(12., 3.), (12., 12.), (20., 12.)]);
        }
        Icon::Globe => {
            circle(12., 12., 9., false);
            line(&[(3., 12.), (21., 12.)]);
            cairo_move_to(cr, 12., 3.);
            cairo_line_to(cr, 8., 7.);
            cairo_line_to(cr, 7., 12.);
            cairo_line_to(cr, 8., 17.);
            cairo_line_to(cr, 12., 21.);
            cairo_line_to(cr, 16., 17.);
            cairo_line_to(cr, 17., 12.);
            cairo_line_to(cr, 16., 7.);
            cairo_close_path(cr);
            cairo_stroke(cr);
        }
        Icon::RemoteFolder => {
            line(&[
                (6., 18.),
                (4., 17.),
                (3., 14.),
                (4., 11.),
                (7., 10.),
                (8., 7.),
                (11., 5.),
                (15., 6.),
                (17., 9.),
                (20., 10.),
                (21., 13.),
                (20., 16.),
                (18., 18.),
                (6., 18.),
            ]);
        }
        Icon::Stack => {
            line(&[(3., 8.), (12., 3.), (21., 8.), (12., 13.), (3., 8.)]);
            line(&[(3., 12.), (12., 17.), (21., 12.)]);
            line(&[(3., 16.), (12., 21.), (21., 16.)]);
        }
        Icon::Table => {
            rect(3., 4., 18., 16., false);
            line(&[(3., 9.), (21., 9.)]);
            line(&[(3., 14.), (21., 14.)]);
            line(&[(9., 4.), (9., 20.)]);
            line(&[(15., 4.), (15., 20.)]);
        }
        Icon::Sparkles => {
            line(&[
                (9., 3.),
                (10.5, 8.5),
                (16., 10.),
                (10.5, 11.5),
                (9., 17.),
                (7.5, 11.5),
                (2., 10.),
                (7.5, 8.5),
                (9., 3.),
            ]);
            line(&[
                (18., 13.),
                (19., 16.),
                (22., 17.),
                (19., 18.),
                (18., 21.),
                (17., 18.),
                (14., 17.),
                (17., 16.),
                (18., 13.),
            ]);
        }
        Icon::SplitView => {
            rect(3., 5., 18., 14., false);
            line(&[(12., 5.), (12., 19.)]);
        }
        Icon::Sidebar => {
            rect(3., 5., 18., 14., false);
            line(&[(9., 5.), (9., 19.)]);
        }
        Icon::Grid => {
            for x in [4., 13.] {
                for y in [4., 13.] {
                    rect(x, y, 7., 7., false);
                }
            }
        }
        Icon::Link => {
            line(&[(10., 14.), (14., 10.)]);
            line(&[
                (8., 16.),
                (6., 18.),
                (4., 18.),
                (3., 16.),
                (3., 14.),
                (8., 9.),
                (11., 9.),
            ]);
            line(&[
                (16., 8.),
                (18., 6.),
                (20., 6.),
                (21., 8.),
                (21., 10.),
                (16., 15.),
                (13., 15.),
            ]);
        }
        Icon::Edit => {
            line(&[
                (4., 20.),
                (5., 15.),
                (16., 4.),
                (20., 8.),
                (9., 19.),
                (4., 20.),
            ]);
            line(&[(14., 6.), (18., 10.)]);
        }
        _ => unreachable!(),
    }
    cairo_destroy(cr);
    Some(Surface {
        native,
        pixel_width: pixels,
        pixel_height: pixels,
    })
}

unsafe fn load(theme: Ptr, name: &str, size: i32, scale: i32, color: u32) -> Option<Surface> {
    const GTK_ICON_LOOKUP_FORCE_SIZE: u32 = 1 << 4;
    let info = gtk_icon_theme_lookup_icon_for_scale(
        theme,
        c(name).as_ptr(),
        size,
        scale,
        GTK_ICON_LOOKUP_FORCE_SIZE,
    );
    if info.is_null() {
        return None;
    }
    let channel = |shift: u32| f64::from((color >> shift) as u8) / 255.;
    let foreground = Rgba {
        red: channel(16),
        green: channel(8),
        blue: channel(0),
        alpha: 1.,
    };
    let pixbuf = gtk_icon_info_load_symbolic(
        info,
        &foreground,
        std::ptr::null(),
        std::ptr::null(),
        std::ptr::null(),
        null_mut(),
        null_mut(),
    );
    g_object_unref(info);
    if pixbuf.is_null() {
        return None;
    }
    let mut pixbuf = pixbuf;
    if name == "non-starred-symbolic"
        && gdk_pixbuf_get_n_channels(pixbuf) == 4
        && gdk_pixbuf_get_rowstride(pixbuf) == gdk_pixbuf_get_width(pixbuf) * 4
    {
        // GTK may share its icon cache. Only modify our private copy.
        let owned = gdk_pixbuf_copy(pixbuf);
        if !owned.is_null() {
            g_object_unref(pixbuf);
            pixbuf = owned;
            let mut len = 0;
            let ptr = gdk_pixbuf_get_pixels_with_length(owned, &mut len);
            if !ptr.is_null() {
                restore_alpha(std::slice::from_raw_parts_mut(ptr, len as usize));
            }
        }
    }
    let native = gdk_cairo_surface_create_from_pixbuf(pixbuf, scale, null_mut());
    g_object_unref(pixbuf);
    if native.is_null() {
        return None;
    }
    if cairo_surface_status(native) != 0 {
        cairo_surface_destroy(native);
        return None;
    }
    Some(Surface {
        native,
        pixel_width: cairo_image_surface_get_width(native),
        pixel_height: cairo_image_surface_get_height(native),
    })
}

/// Drop a theme icon, so that the widget can show another picture.
pub(in super::super) unsafe fn forget(image: Ptr) {
    g_object_set_data(image, CONTENT.as_ptr(), null_mut());
}

unsafe fn set_deferred(image: Ptr, name: &str, size: i32) {
    gtk_image_set_from_icon_name(image, c(resolve(name)).as_ptr(), 1);
    gtk_image_set_pixel_size(image, size);
}

unsafe fn get_content(image: Ptr) -> Option<&'static Content> {
    g_object_get_data(image, CONTENT.as_ptr())
        .cast::<Content>()
        .as_ref()
}

unsafe extern "C" fn free_content(data: Ptr) {
    drop(Box::from_raw(data.cast::<Content>()));
}

unsafe extern "C" fn draw_icon(image: Ptr, cr: Ptr, _: Ptr) -> i32 {
    let Some(content) = get_content(image) else {
        return 0;
    };
    let scale = f64::from(content.key.scale);
    let x = (f64::from(gtk_widget_get_allocated_width(image))
        - f64::from(content.surface.pixel_width) / scale)
        / 2.;
    let y = (f64::from(gtk_widget_get_allocated_height(image))
        - f64::from(content.surface.pixel_height) / scale)
        / 2.;
    cairo_save(cr);
    cairo_set_source_surface(cr, content.surface.native, x, y);
    cairo_paint(cr);
    cairo_restore(cr);
    1
}

#[cfg(feature = "diagnostics")]
pub(in super::super) unsafe fn verifies_surface(
    image: Ptr,
    name: &str,
    size: i32,
    style: Style,
) -> bool {
    get_content(image).is_some_and(|content| {
        content.key.name == name
            && content.key.size == size.max(1)
            && content.key.color == style.rgb()
            && content.resolved == resolve(name)
            && content.surface.pixel_width > 0
            && content.surface.pixel_height > 0
    })
}

unsafe fn invalidate(data: Ptr) {
    let state = &*data.cast::<Invalidation>();
    if !state.dirty.replace(true) && g_idle_add(refresh, state.window.0 as Ptr) == 0 {
        state.dirty.set(false);
    }
}

unsafe extern "C" fn theme_changed(_: Ptr, data: Ptr) {
    invalidate(data);
}

unsafe extern "C" fn scale_changed(_: Ptr, _: Ptr, data: Ptr) {
    invalidate(data);
}

unsafe extern "C" fn refresh(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let Ok(mut holder) = slot.try_borrow_mut() else {
                return 1;
            };
            if let Some(h) = holder.as_mut()
                && h.icons.dirty.dirty.get()
            {
                h.render();
            }
            0
        })
    })
    .unwrap_or(0)
}

#[test]
fn unstarred_icon_preserves_edges_and_tint() {
    let mut rgba = [0, 0, 0, 0, 5, 6, 7, 44, 5, 6, 7, 89];
    restore_alpha(&mut rgba);
    assert_eq!(rgba, [0, 0, 0, 0, 5, 6, 7, 126, 5, 6, 7, 255]);
    let previous = rgba;
    restore_alpha(&mut rgba);
    assert_eq!(rgba, previous);
}
