use super::*;
use std::{cell::Cell, collections::VecDeque, rc::Rc};

const CONTENT: &CStr = c"naru-icon-content";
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

pub(in super::super) struct Cache {
    window: Ptr,
    theme: Ptr,
    signals: [std::ffi::c_ulong; 2],
    dirty: Box<Cell<bool>>,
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
        && (std::env::var_os("NARU_DIAGNOSTIC_GTK_RECREATE").is_some()
            || std::env::var_os("NARU_DIAGNOSTIC_GTK_LAZY_ICONS").is_some())
}

impl Cache {
    pub(in super::super) unsafe fn new(window: Ptr) -> Self {
        let theme = g_object_ref(gtk_icon_theme_get_default());
        let dirty = Box::new(Cell::new(false));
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
        if self.dirty.replace(false) {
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
            let rendered = load(self.theme, resolved, size, scale, color).or_else(|| {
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
            g_signal_handler_disconnect(self.theme, self.signals[0]);
            g_signal_handler_disconnect(self.window, self.signals[1]);
            g_object_unref(self.theme);
            g_object_unref(self.window);
        }
    }
}

fn bytes(surface: &Surface) -> usize {
    surface.pixel_width as usize * surface.pixel_height as usize * 4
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
    if !(*data.cast::<Cell<bool>>()).replace(true) {
        g_idle_add(refresh, null_mut());
    }
}

unsafe extern "C" fn theme_changed(_: Ptr, data: Ptr) {
    invalidate(data);
}

unsafe extern "C" fn scale_changed(_: Ptr, _: Ptr, data: Ptr) {
    invalidate(data);
}

unsafe extern "C" fn refresh(_: Ptr) -> i32 {
    HOST.with(|slot| {
        let Ok(mut holder) = slot.try_borrow_mut() else {
            return 1;
        };
        if let Some(h) = holder.as_mut()
            && h.icons.dirty.get()
        {
            h.render();
        }
        0
    })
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
