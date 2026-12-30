use crate::Demo;
use onbit_ui::*;
const SOURCE: &str = include_str!("native.rs");
pub const DEMOS: &[Demo] = &[demo!(
    "ui.native",
    "Native Surface",
    "Draw in a native view below other controls.",
    native
)];

fn native(ui: &mut Ui, s: &State) {
    // The application moves the sun of the view named "moving".
    let name = if s.on("setting.2") {
        "moving"
    } else {
        "landscape"
    };
    let height = if s.on("alternate") { 120 } else { 180 };
    ui.flow()
        .w(if s.on("alternate") { 320 } else { 480 })
        .h(height)
        .center()
        .children(|col| {
            col.slot(480, height, |ui, [x, y, w, h]| {
                controls::NativeSurface::new()
                    .inset(if s.on("setting.0") { 8 } else { 0 })
                    .cursor(Some(Cursor::Crosshair))
                    // Screen readers read the role, the label and the value.
                    .role(SurfaceRole::Image)
                    .label("Morning landscape".into())
                    .value(if s.on("setting.2") {
                        "The sun is moving".into()
                    } else {
                        "The sun is still".into()
                    })
                    .show(ui, [x, y, w, h], name);
                // A translucent gradient over the application's drawing.
                let shade = Gradient::new(90)
                    .stop(0., 0x111827)
                    .stop_alpha(1., 0x111827, 0.2);
                ui.panel([x + 16, y + 16, 120, 24], Fill::Gradient(shade), 12);
                let title = if s.on("setting.1") { 0 } else { 136 };
                let top = y + h - 60;
                ui.panel([x + 16, top - 12, title + 96, 56], Fill::Card, 8);
                if title > 0 {
                    let label = [x + 28, top, 124, 32];
                    ui.text(label, "Morning hills", Style::Heading);
                }
                // Tooltips show over a native view too.
                ui.tooltip("Keep this picture", |ui| {
                    ui.button(
                        [x + title + 28, top, 72, 32],
                        "Like",
                        Action::status("Liked"),
                        Button::Normal,
                    );
                });
            });
        });
}

pub(super) fn draw_surface(
    name: &str,
    surface: NativeHandle,
    event: SurfaceEvent,
    view: &mut Option<(NativeHandle, i32, i32, f64, bool)>,
    sun: u32,
) {
    // Call this function from Application::native_surface. `view` is the moving
    // view: handle, pixel width and height, scale and whether it is on screen.
    // Return `sun_moves` from Application::animating, call `move_sun` from
    // Application::tick and request a redraw after Visible(true), which starts
    // the timer.
    match event {
        SurfaceEvent::Resized {
            width,
            height,
            scale,
        } => {
            let pixel = |n: i32| (f64::from(n) * scale).round().max(1.) as i32;
            let (width, height) = (pixel(width), pixel(height));
            let pixels = landscape(width, height, sun);
            show_pixels(surface, width, height, scale, &pixels);
            if name == "moving" {
                let shown = view.is_some_and(|old| old.0 == surface && old.4);
                *view = Some((surface, width, height, scale, shown));
            }
        }
        SurfaceEvent::Visible(visible) => {
            if let Some(view) = view.as_mut().filter(|view| view.0 == surface) {
                view.4 = visible;
            }
        }
        SurfaceEvent::Removed => {
            if view.is_some_and(|view| view.0 == surface) {
                *view = None;
            }
            release_pixels(surface);
        }
        SurfaceEvent::Created => {}
    }
}

pub(super) fn sun_moves(
    view: &Option<(NativeHandle, i32, i32, f64, bool)>,
    reduced_motion: bool,
) -> bool {
    // No timer while the view is hidden or removed, or when the system asks
    // for reduced motion.
    !reduced_motion && view.is_some_and(|view| view.4)
}

pub(super) fn move_sun(view: &Option<(NativeHandle, i32, i32, f64, bool)>, sun: &mut u32) {
    if let Some((surface, width, height, scale, true)) = *view {
        *sun = sun.wrapping_add(1);
        let pixels = landscape(width, height, *sun);
        show_pixels(surface, width, height, scale, &pixels);
    }
}

fn landscape(width: i32, height: i32, sun: u32) -> Vec<u32> {
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    // The sun drifts right and comes back from the left. Sizes are in heights.
    let span = f64::from(width) / f64::from(height) + 0.28;
    let sun = (2.04 + f64::from(sun) * 0.004) % span - 0.14;
    // Both ridgelines depend only on the column.
    let columns: Vec<_> = (0..width)
        .map(|column| {
            let x = f64::from(column) / f64::from(height);
            let near = 0.76 + 0.09 * (x * 3.1).sin();
            let far = 0.58 + 0.12 * (x * 2.3 + 2.).sin();
            (x, near, far)
        })
        .collect();
    let middle = columns.partition_point(|&(x, ..)| x < sun);
    let mut pixels = vec![0xa8d5ee; width as usize * height as usize];
    for (row, line) in pixels.chunks_exact_mut(width as usize).enumerate() {
        let y = row as f64 / f64::from(height);
        let dy = y - 0.3;
        // The sun stays above the hills. Distance is monotonic on each
        // side of its center, even when it straddles the edge of the view.
        if dy.abs() < 0.14 {
            let left = columns[..middle].partition_point(|&(x, ..)| (x - sun).hypot(dy) >= 0.14);
            let right = columns[middle..].partition_point(|&(x, ..)| (x - sun).hypot(dy) < 0.14);
            line[left..middle + right].fill(0xffe9b0);
        } else if y > 0.76 + 0.09 {
            line.fill(0x1f5b4f);
        } else if y > 0.58 - 0.12 {
            for (pixel, &(_, near, far)) in line.iter_mut().zip(&columns) {
                if y > near {
                    *pixel = 0x1f5b4f;
                } else if y > far {
                    *pixel = 0x5fa58d;
                }
            }
        }
    }
    pixels
}

fn show_pixels(surface: NativeHandle, width: i32, height: i32, scale: f64, pixels: &[u32]) {
    type Ptr = *mut std::ffi::c_void;
    let _ = (width, height, scale, pixels);
    // The handle is valid for the whole callback, on the window thread.
    match surface {
        #[cfg(target_os = "macos")]
        NativeHandle::AppKit(view) => unsafe {
            #[link(name = "objc")]
            unsafe extern "C" {
                fn sel_registerName(name: *const std::ffi::c_char) -> Ptr;
                fn objc_msgSend();
            }
            #[link(name = "CoreGraphics", kind = "framework")]
            unsafe extern "C" {
                fn CGColorSpaceCreateDeviceRGB() -> Ptr;
                fn CGColorSpaceRelease(space: Ptr);
                fn CGBitmapContextCreate(
                    data: Ptr,
                    width: usize,
                    height: usize,
                    bits: usize,
                    row_bytes: usize,
                    space: Ptr,
                    info: u32,
                ) -> Ptr;
                fn CGBitmapContextCreateImage(context: Ptr) -> Ptr;
                fn CGContextRelease(context: Ptr);
                fn CGImageRelease(image: Ptr);
            }
            // 32-bit little endian, with an unused first byte.
            const XRGB: u32 = (2 << 12) | 6;
            let mut pixels = pixels.to_vec();
            let space = CGColorSpaceCreateDeviceRGB();
            let context = CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width as usize,
                height as usize,
                8,
                width as usize * 4,
                space,
                XRGB,
            );
            let image = CGBitmapContextCreateImage(context);
            let send = objc_msgSend as unsafe extern "C" fn();
            let get: extern "C" fn(Ptr, Ptr) -> Ptr = std::mem::transmute(send);
            let set: extern "C" fn(Ptr, Ptr, Ptr) = std::mem::transmute(send);
            let layer = get(view.as_ptr(), sel_registerName(c"layer".as_ptr()));
            set(layer, sel_registerName(c"setContents:".as_ptr()), image);
            CGImageRelease(image);
            CGContextRelease(context);
            CGColorSpaceRelease(space);
        },
        #[cfg(windows)]
        NativeHandle::Win32(window) => unsafe {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn FindWindowExW(parent: Ptr, after: Ptr, class: *const u16, title: Ptr) -> Ptr;
                fn CreateWindowExW(
                    extended: u32,
                    class: *const u16,
                    title: Ptr,
                    style: u32,
                    x: i32,
                    y: i32,
                    width: i32,
                    height: i32,
                    parent: Ptr,
                    menu: Ptr,
                    instance: Ptr,
                    data: Ptr,
                ) -> Ptr;
                fn SendMessageW(window: Ptr, message: u32, kind: usize, value: Ptr) -> Ptr;
            }
            #[link(name = "gdi32")]
            unsafe extern "system" {
                fn CreateBitmap(
                    w: i32,
                    h: i32,
                    planes: u32,
                    bits: u32,
                    data: *const std::ffi::c_void,
                ) -> Ptr;
                fn DeleteObject(object: Ptr) -> i32;
            }
            const STM_SETIMAGE: u32 = 0x0172;
            // WS_CHILD, WS_VISIBLE and SS_BITMAP.
            const PICTURE: u32 = 0x4000_0000 | 0x1000_0000 | 0x0e;
            let none = std::ptr::null_mut();
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let mut picture = FindWindowExW(window.as_ptr(), none, class.as_ptr(), none);
            if picture.is_null() {
                picture = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    none,
                    PICTURE,
                    0,
                    0,
                    width,
                    height,
                    window.as_ptr(),
                    none,
                    none,
                    none,
                );
            }
            let bitmap = CreateBitmap(width, height, 1, 32, pixels.as_ptr().cast());
            let previous = SendMessageW(picture, STM_SETIMAGE, 0, bitmap);
            if !previous.is_null() {
                DeleteObject(previous);
            }
        },
        #[cfg(target_os = "linux")]
        NativeHandle::Gtk(widget) => unsafe {
            #[link(name = "cairo")]
            unsafe extern "C" {
                fn cairo_image_surface_create(format: i32, width: i32, height: i32) -> Ptr;
                fn cairo_image_surface_get_data(image: Ptr) -> *mut u8;
                fn cairo_image_surface_get_stride(image: Ptr) -> i32;
                fn cairo_surface_mark_dirty(image: Ptr);
                fn cairo_surface_set_device_scale(image: Ptr, x: f64, y: f64);
                fn cairo_surface_destroy(image: Ptr);
                fn cairo_set_source_surface(context: Ptr, image: Ptr, x: f64, y: f64);
                fn cairo_paint(context: Ptr);
            }
            #[link(name = "gobject-2.0")]
            unsafe extern "C" {
                fn g_object_get_data(object: Ptr, key: *const std::ffi::c_char) -> Ptr;
                fn g_object_set_data_full(
                    object: Ptr,
                    key: *const std::ffi::c_char,
                    data: Ptr,
                    destroy: unsafe extern "C" fn(Ptr),
                );
            }
            #[link(name = "gtk-4")]
            unsafe extern "C" {
                fn gtk_widget_queue_draw(widget: Ptr);
                fn gtk_drawing_area_set_draw_func(
                    widget: Ptr,
                    draw: unsafe extern "C" fn(Ptr, Ptr, i32, i32, Ptr),
                    data: Ptr,
                    destroy: Option<unsafe extern "C" fn(Ptr)>,
                );
            }
            const PICTURE: &std::ffi::CStr = c"landscape";
            unsafe extern "C" fn draw(widget: Ptr, context: Ptr, _: i32, _: i32, _: Ptr) {
                unsafe {
                    let image = g_object_get_data(widget, PICTURE.as_ptr());
                    cairo_set_source_surface(context, image, 0., 0.);
                    cairo_paint(context);
                }
            }
            let widget = widget.as_ptr();
            // CAIRO_FORMAT_RGB24 keeps a 32-bit pixel with an unused byte.
            let image = cairo_image_surface_create(1, width, height);
            let data = cairo_image_surface_get_data(image);
            let stride = cairo_image_surface_get_stride(image) as usize;
            for (row, line) in pixels.chunks_exact(width as usize).enumerate() {
                let target = data.add(row * stride).cast::<u32>();
                std::ptr::copy_nonoverlapping(line.as_ptr(), target, line.len());
            }
            cairo_surface_mark_dirty(image);
            cairo_surface_set_device_scale(image, scale, scale);
            if g_object_get_data(widget, PICTURE.as_ptr()).is_null() {
                let none = std::ptr::null_mut();
                gtk_drawing_area_set_draw_func(widget, draw, none, None);
            }
            g_object_set_data_full(widget, PICTURE.as_ptr(), image, cairo_surface_destroy);
            gtk_widget_queue_draw(widget);
        },
        _ => {}
    }
}

fn release_pixels(surface: NativeHandle) {
    // The layer and the GTK widget own their pictures. Windows does not
    // delete the bitmap of a STATIC control.
    match surface {
        #[cfg(windows)]
        NativeHandle::Win32(window) => unsafe {
            type Ptr = *mut std::ffi::c_void;
            #[link(name = "user32")]
            unsafe extern "system" {
                fn FindWindowExW(parent: Ptr, after: Ptr, class: *const u16, title: Ptr) -> Ptr;
                fn SendMessageW(window: Ptr, message: u32, kind: usize, value: Ptr) -> Ptr;
            }
            #[link(name = "gdi32")]
            unsafe extern "system" {
                fn DeleteObject(object: Ptr) -> i32;
            }
            const STM_SETIMAGE: u32 = 0x0172;
            let none = std::ptr::null_mut();
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let picture = FindWindowExW(window.as_ptr(), none, class.as_ptr(), none);
            if !picture.is_null() {
                let bitmap = SendMessageW(picture, STM_SETIMAGE, 0, none);
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
            }
        },
        _ => {}
    }
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.native" => &["Inset picture", "Hide title", "Animate"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::landscape;

    #[test]
    fn scanlines_match_the_per_pixel_scene_at_all_edges() {
        for (width, height) in [
            (1, 1),
            (1, 180),
            (320, 1),
            (43, 137),
            (77, 30),
            (320, 120),
            (480, 180),
            (477, 253),
            (960, 360),
        ] {
            let span = width as f64 / height as f64 + 0.28;
            let wrap = ((span - 2.04).rem_euclid(span) / 0.004) as u32;
            for frame in [
                0,
                17,
                wrap.saturating_sub(1),
                wrap,
                wrap + 1,
                wrap + 35,
                wrap + 70,
                u32::MAX,
            ] {
                let center = (2.04 + f64::from(frame) * 0.004) % span - 0.14;
                let drawn = landscape(width, height, frame);
                assert_eq!(drawn.len(), (width * height) as usize);
                for (i, &pixel) in drawn.iter().enumerate() {
                    let x = f64::from(i as i32 % width) / f64::from(height);
                    let y = f64::from(i as i32 / width) / f64::from(height);
                    let reference = if y > 0.76 + 0.09 * (x * 3.1).sin() {
                        0x1f5b4f
                    } else if y > 0.58 + 0.12 * (x * 2.3 + 2.).sin() {
                        0x5fa58d
                    } else if (x - center).hypot(y - 0.3) < 0.14 {
                        0xffe9b0
                    } else {
                        0xa8d5ee
                    };
                    assert_eq!(
                        pixel, reference,
                        "{width}x{height} frame {frame}, pixel {i}"
                    );
                }
            }
        }
    }
}
