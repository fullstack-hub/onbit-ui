//! A changing native button caption on Wayland. On GTK 4.14 the Cairo
//! renderer carries damage from one busy window buffer to the next. A
//! small, input-transparent subsurface lets the compositor refresh the
//! caption without repainting the window. GTK keeps the button and its
//! accessible name. Any unsupported layout stays on the normal GTK path.
use super::digits::{Digits, raster};
use super::*;
use gtk::{cairo, pango};
use std::os::fd::{AsFd, AsRawFd};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer, wl_callback, wl_compositor, wl_region, wl_registry, wl_shm, wl_shm_pool,
        wl_subcompositor, wl_subsurface, wl_surface,
    },
};
#[derive(Default)]
struct State {
    ready: bool,
    busy: [bool; 3],
}
impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.ready = true;
    }
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore wl_subcompositor::WlSubcompositor);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_region::WlRegion);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore wl_subsurface::WlSubsurface);
impl Dispatch<wl_buffer::WlBuffer, usize> for State {
    fn event(
        state: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        slot: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.busy[*slot] = false;
    }
}
struct Buffer {
    buffer: wl_buffer::WlBuffer,
    image: cairo::ImageSurface,
}
pub(super) struct Layer {
    digits: Option<Digits>,
    spoken: Option<(gtk::Button, gtk::Label, Instant)>,
    #[cfg(test)]
    last: usize,
    source: Option<glib::SourceId>,
    pending: Option<Instant>,
    state: State,
    label: gtk::Widget,
    deferred: RefCell<Option<String>>,
    layout: pango::Layout,
    queue: EventQueue<State>,
    surface: wl_surface::WlSurface,
    sub: wl_subsurface::WlSubsurface,
    buffers: Vec<Buffer>,
    rect: [i32; 4],
    scale: i32,
    _display: gdk::Display,
}
impl Drop for Layer {
    fn drop(&mut self) {
        if let Some(source) = self.source.take() {
            source.remove();
        }
        self.sub.destroy();
        if let Some((button, _title, _)) = self.spoken.take()
            && self.label.parent().as_ref() == Some(button.upcast_ref())
        {
            button.reset_relation(gtk::AccessibleRelation::LabelledBy);
            if let Some(text) = self.deferred.get_mut().as_deref() {
                button.update_property(&[gtk::accessible::Property::Label(text)]);
            }
        }
        if let Some(text) = self.deferred.get_mut().take() {
            self.label.set_property("text", text);
        }
        self.label.set_child_visible(true);
        self.label.queue_draw();
        self.surface.destroy();
        for b in &self.buffers {
            b.buffer.destroy();
        }
    }
}
impl Layer {
    fn new(w: &gtk::Widget, rect: [i32; 4], id: WindowId) -> Option<Self> {
        let [x, y, width, height] = rect;
        if width <= 0 || height <= 0 || width > 2048 || height > 200 {
            return None;
        }
        let native = w.native()?;
        let target = native.surface()?;
        let display = target.display();
        let scale = w.scale_factor();
        if display.type_().name() != "GdkWaylandDisplay" || !(1..=4).contains(&scale) {
            return None;
        }
        // Some GTK installations only include the X11 backend.
        unsafe extern "C" {
            fn dlsym(lib: Ptr, name: Str) -> Ptr;
        }
        // SAFETY: GDK owns the connection and parent. Use the matching
        // Wayland display and surface accessors, retain the display through
        // queue teardown and drop the subsurface before unmap or destroy.
        let (conn, surface_id) = unsafe {
            type Get = unsafe extern "C" fn(Ptr) -> Ptr;
            let get_display = NonNull::new(dlsym(
                null_mut(),
                c"gdk_wayland_display_get_wl_display".as_ptr(),
            ))?;
            let get_surface = NonNull::new(dlsym(
                null_mut(),
                c"gdk_wayland_surface_get_wl_surface".as_ptr(),
            ))?;
            let d = NonNull::new(std::mem::transmute::<Ptr, Get>(get_display.as_ptr())(
                display.as_ptr().cast(),
            ))?;
            let s = NonNull::new(std::mem::transmute::<Ptr, Get>(get_surface.as_ptr())(
                target.as_ptr().cast(),
            ))?;
            (
                Connection::from_backend(Backend::from_foreign_display(d.as_ptr().cast())),
                ObjectId::from_ptr(wl_surface::WlSurface::interface(), s.as_ptr().cast()).ok()?,
            )
        };
        let parent = wl_surface::WlSurface::from_id(&conn, surface_id).ok()?;
        let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
        let q = queue.handle();
        let compositor: wl_compositor::WlCompositor = globals.bind(&q, 1..=4, ()).ok()?;
        let subs: wl_subcompositor::WlSubcompositor = globals.bind(&q, 1..=1, ()).ok()?;
        let shm: wl_shm::WlShm = globals.bind(&q, 1..=1, ()).ok()?;
        if scale != 1 && compositor.version() < 3 {
            return None;
        }
        // Wayland positions and Pango widths use logical coordinates.
        // The shared buffer stores device pixels, including at HiDPI.
        let (pixel_width, pixel_height) = (width * scale, height * scale);
        let size = pixel_width.checked_mul(pixel_height)?.checked_mul(4)?;
        if size > 2 * 1024 * 1024 {
            return None;
        }
        let fd =
            rustix::fs::memfd_create(c"onbit-caption", rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        rustix::fs::ftruncate(&fd, size as u64 * 3).ok()?;
        let pool = shm.create_pool(fd.as_fd(), size * 3, &q, ());
        let mut buffers = Vec::new();
        for i in 0..3 {
            // SAFETY: these are disjoint ranges of our private, fixed-size
            // memfd. Never write a slot until wl_buffer.release returns it.
            let mmap = unsafe {
                memmap2::MmapOptions::new()
                    .offset(i as u64 * size as u64)
                    .len(size as usize)
                    .map_mut(&fd)
                    .ok()?
            };
            let image = cairo::ImageSurface::create_for_data(
                mmap,
                cairo::Format::ARgb32,
                pixel_width,
                pixel_height,
                pixel_width * 4,
            )
            .ok()?;
            image.set_device_scale(scale.into(), scale.into());
            let buffer = pool.create_buffer(
                i * size,
                pixel_width,
                pixel_height,
                pixel_width * 4,
                wl_shm::Format::Argb8888,
                &q,
                i as usize,
            );
            buffers.push(Buffer { image, buffer });
        }
        pool.destroy();
        let surface = compositor.create_surface(&q, ());
        if scale != 1 {
            surface.set_buffer_scale(scale);
        }
        let region = compositor.create_region(&q, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let sub = subs.get_subsurface(&surface, &parent, &q, ());
        sub.set_position(x, y);
        sub.set_desync();
        subs.destroy();
        // GDK reads the shared socket. Only dispatch our own pending
        // callbacks here. The GTK tick also checks them if GDK read first.
        let source = glib::source::unix_fd_add_local(
            queue.as_fd().as_raw_fd(),
            glib::IOCondition::IN,
            move |_, _| {
                with(id, |h| {
                    if h.caption.is_some() {
                        h.frame_tick()
                    }
                });
                glib::ControlFlow::Continue
            },
        );
        let layout = w.create_pango_layout(None);
        layout.set_width(width * pango::SCALE);
        layout.set_height(height * pango::SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_alignment(pango::Alignment::Center);
        layout.set_ellipsize(pango::EllipsizeMode::End);
        w.set_child_visible(false);
        Some(Self {
            #[cfg(test)]
            last: 0,
            digits: None,
            spoken: None,
            queue,
            surface,
            sub,
            buffers,
            rect,
            scale,
            _display: display,
            source: Some(source),
            state: State::default(),
            pending: None,
            label: w.clone(),
            deferred: RefCell::new(None),
            layout,
        })
    }
    // The presentation-only inscription is unmapped while this layer
    // draws. Keep the button's live accessible name in mount(), but only
    // set the hidden child's text once, just before GTK shows it again.
    pub(super) fn defer(&self, button: &gtk::Button, text: &str) -> bool {
        if self.label.parent().as_ref() != Some(button.upcast_ref()) {
            return false;
        }
        text.clone_into(self.deferred.borrow_mut().get_or_insert_with(String::new));
        true
    }
    // AT-SPI reads the current name from LabelledBy, even between change
    // notifications. Keep the label outside the visual tree so GTK does not
    // expose or announce a second control. Coalesce only the unsolicited
    // notifications for an animated caption. Explicit names pass through.
    pub(super) fn update_name(
        &mut self,
        button: &gtk::Button,
        name: &str,
        changed: bool,
        explicit: bool,
    ) -> bool {
        if self.label.parent().as_ref() != Some(button.upcast_ref()) {
            return changed;
        }
        if explicit || self.deferred.borrow().as_deref() != Some(name) {
            if self.spoken.take().is_some() {
                button.reset_relation(gtk::AccessibleRelation::LabelledBy);
                return true;
            }
            return changed;
        }
        if !changed {
            return false;
        }
        if let Some((_, title, last)) = &mut self.spoken {
            title.update_property(&[gtk::accessible::Property::Label(name)]);
            if last.elapsed() < Duration::from_millis(50) {
                return false;
            }
            *last = Instant::now();
        } else {
            let title = gtk::Label::new(Some(name));
            button.update_relation(&[gtk::accessible::Relation::LabelledBy(&[title.upcast_ref()])]);
            self.spoken = Some((button.clone(), title, Instant::now()));
        }
        true
    }
    // None restores GTK when an unmapped/occluded surface stops
    // receiving callbacks. Never advance an animation on a timeout.
    pub(super) fn ready(&mut self) -> Option<bool> {
        self.queue.dispatch_pending(&mut self.state).ok()?;
        if std::mem::take(&mut self.state.ready) {
            self.pending = None;
            return Some(true);
        }
        (self.pending?.elapsed() < Duration::from_millis(250)).then_some(false)
    }

    #[cfg(test)]
    pub(super) fn test_pixels(&self) -> Vec<u8> {
        let mut data = Vec::new();
        self.buffers[self.last]
            .image
            .with_data(|src| data.extend_from_slice(src))
            .unwrap();
        data
    }
    #[cfg(test)]
    pub(super) fn check_digits(&self) {
        let image = || {
            let [_, _, w, h] = self.rect;
            let image =
                cairo::ImageSurface::create(cairo::Format::ARgb32, w * self.scale, h * self.scale)
                    .unwrap();
            image.set_device_scale(self.scale.into(), self.scale.into());
            image
        };
        let mut pixels = [image(), image(), image()];
        let reference = image();
        let mut digits = Digits::new(&self.label, &self.layout, "저장 ", 3, &pixels[0]);
        let layout = self.layout.copy();
        for (i, value) in ["107", "348", "992", "108", "346", "102", "007", "365"]
            .iter()
            .enumerate()
        {
            let slot = i % 3;
            let buffer = &mut pixels[slot];
            if digits.blit(slot, value.as_bytes(), buffer).is_none() {
                return;
            } // Proportional font.
            layout.set_text(&format!("저장 {value}"));
            raster(&self.label, &reference, &layout).unwrap();
            reference
                .with_data(|expected| buffer.with_data(|got| assert!(expected == got)).unwrap())
                .unwrap();
        }
    }
    fn draw(&mut self, text: &str) -> Option<()> {
        let slot = self.state.busy.iter().position(|busy| !*busy)?;
        let buffer = &mut self.buffers[slot];
        let prefix = text.trim_end_matches(|c: char| c.is_ascii_digit());
        let count = text.len() - prefix.len();
        let mut drawn = false;
        if (1..=12).contains(&count) && (prefix.is_empty() || prefix.ends_with(' ')) {
            if self
                .digits
                .as_ref()
                .is_some_and(|t| !t.matches(&self.label, &self.layout, prefix, count))
            {
                self.digits = None;
            }
            // Wait for a repeated format. A different sentence ending in a
            // number every frame should only pay for one normal layout.
            if self.digits.is_none()
                && self.layout.text().strip_prefix(prefix).is_some_and(|tail| {
                    tail.len() == count && tail.bytes().all(|b| b.is_ascii_digit())
                })
            {
                self.digits = Some(Digits::new(
                    &self.label,
                    &self.layout,
                    prefix,
                    count,
                    &buffer.image,
                ));
            }
            drawn = self
                .digits
                .as_mut()
                .and_then(|t| t.blit(slot, &text.as_bytes()[prefix.len()..], &mut buffer.image))
                .is_some();
        } else {
            self.digits = None;
        }
        if !drawn {
            self.layout.set_text(text);
            if self.layout.line_count() != 1 || self.layout.is_ellipsized() {
                return None;
            }
            raster(&self.label, &buffer.image, &self.layout)?;
        }
        buffer.image.flush();
        #[cfg(test)]
        {
            self.last = slot;
        }
        self.state.busy[slot] = true;
        self.surface.attach(Some(&buffer.buffer), 0, 0);
        self.surface.damage(0, 0, self.rect[2], self.rect[3]);
        if self.pending.is_none() {
            self.surface.frame(&self.queue.handle(), ());
            self.pending = Some(Instant::now());
        }
        self.surface.commit();
        self.queue.flush().ok()
    }
}
fn bounds(w: &gtk::Widget) -> Option<[i32; 4]> {
    let n = w.native()?;
    let (x, y) = n.surface_transform();
    let r = w.compute_bounds(&n)?;
    let left = r.x() + x as f32;
    let top = r.y() + y as f32;
    if left.fract() != 0.
        || top.fract() != 0.
        || r.width() != w.width() as f32
        || r.height() != w.height() as f32
    {
        return None;
    }
    Some([left as i32, top as i32, w.width(), w.height()])
}

impl Host {
    pub(super) fn refresh_caption(&mut self, next: &Ui, i: usize) -> Option<()> {
        if !self.model.wants_animation_frames()
            || !self.window.is_mapped()
            || !self.window.settings().is_gtk_enable_animations()
            || !next.scrolls.is_empty()
            || next.item_opacity(i) != 1.
            || !next.is_enabled(i)
            || !self.window.renderer()?.is::<gtk::gsk::CairoRenderer>()
        {
            return None;
        }
        let item = &next.items[i];
        // The overlay is always above ordinary controls. Wait for a
        // stable allocation before considering later siblings.
        if self.ui.items.len() != next.items.len()
            || self.ui.items[i + 1..]
                .iter()
                .zip(&next.items[i + 1..])
                .any(|(old, new)| old.rect != new.rect)
        {
            return None;
        }
        let button = self.widgets[i].downcast_ref::<gtk::Button>()?;
        let label = button.child()?;
        if label.opacity() != 1.
            || button.opacity() != 1.
            || label.type_().name() != "GtkInscription"
            || !button.is_mapped()
            || !button.is_sensitive()
            || label.width() <= 0
            || label.height() <= 0
        {
            return None;
        }
        let rect = bounds(&label)?;
        let r = label.compute_bounds(&self.canvas)?;
        if r.x() < 0.
            || r.y() < 0.
            || r.x() + r.width() > self.canvas.width() as f32
            || r.y() + r.height() > self.canvas.height() as f32
            || self.widgets[i + 1..].iter().any(|w| {
                w.compute_bounds(&self.canvas)
                    .is_none_or(|b| b.intersection(&r).is_some())
            })
        {
            return None;
        }
        if self
            .caption
            .as_ref()
            .is_none_or(|l| l.label != label || l.rect != rect || l.scale != label.scale_factor())
        {
            self.caption = None;
            if !label.is_mapped() {
                return None;
            }
            self.caption = Layer::new(&label, rect, self.id);
        }
        self.caption.as_mut()?.draw(&item.text)
    }
}
