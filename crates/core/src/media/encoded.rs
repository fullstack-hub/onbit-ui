//! A placement holds a job alive while the window needs that resolution.
//! The queue and lookup table keep only weak references to obsolete work.
use super::*;
use crate::{Action, RedrawHandle};
use std::sync::{Mutex, OnceLock, Weak, mpsc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFit {
    Contain,
    Stretch,
}

/// Parse once and retain this handle across calls to Application::render.
#[derive(Clone)]
pub struct Image(Arc<Source>);

struct Source {
    size: [f64; 2],
    data: Data,
    cache: Mutex<Cache>,
}

enum Data {
    #[cfg(feature = "svg")]
    Svg(resvg::usvg::Tree),
    #[cfg(feature = "png")]
    Png(Mutex<Option<Vec<u8>>>),
}

#[derive(Default)]
struct Cache {
    jobs: Vec<Weak<Job>>,
    // Explicit offscreen requests live as long as the source. Window
    // resizes alone still retain only the last completed resolution.
    requested: std::collections::HashMap<[usize; 2], Arc<Job>>,
    // Keep one completed resolution between layouts, even during a resize.
    last: Option<Arc<Job>>,
    preview: Option<Raster>,
}

struct Job {
    size: [usize; 2],
    result: OnceLock<Result<Raster, MediaError>>,
    listeners: Mutex<Vec<RedrawHandle>>,
}

#[derive(Clone)]
pub(crate) struct Placement {
    image: Image,
    pub(crate) decorative: bool,
    job: Option<Arc<Job>>,
}

impl PartialEq for Placement {
    fn eq(&self, other: &Self) -> bool {
        self.decorative == other.decorative && Arc::ptr_eq(&self.image.0, &other.image.0)
    }
}
impl Eq for Placement {}

impl Image {
    fn new(size: [f64; 2], data: Data) -> Self {
        Self(Arc::new(Source {
            size,
            data,
            cache: Mutex::default(),
        }))
    }

    /// Parses a self-contained SVG. No fonts, files or URLs are loaded.
    #[cfg(feature = "svg")]
    pub fn from_svg(text: &str) -> Result<Self, MediaError> {
        use resvg::usvg;
        let mut resolvers = usvg::Resolvers::default();
        resolvers.image_href = usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        };
        let tree = usvg::Tree::from_str(text, &Default::default(), &resolvers)
            .map_err(|_| MediaError::Format)?;
        let size = tree.size();
        Ok(Self::new(
            [size.width().into(), size.height().into()],
            Data::Svg(tree),
        ))
    }

    /// Rasterize a small monochrome theme symbol with the existing SVG decoder.
    #[cfg(all(target_os = "linux", feature = "svg"))]
    #[doc(hidden)]
    pub fn symbolic_svg(text: &str, side: usize, rgb: u32) -> Option<Raster> {
        // GTK handles multi-color state icons and complex theme artwork.
        if !(1..=128).contains(&side)
            || text.len() > 32 * 1024
            || [
                "class=", "<style", "<image", "<text", "<use", "<filter", "<script",
            ]
            .iter()
            .any(|tag| text.contains(tag))
        {
            return None;
        }
        let image = Self::from_svg(text).ok()?;
        if image.0.size[0] != image.0.size[1] {
            return None;
        }
        let mut raster = image.0.data.render([side, side]).ok()?;
        let color = rgb.to_be_bytes();
        for pixel in Arc::get_mut(&mut raster.pixels)?.chunks_exact_mut(4) {
            pixel[..3].copy_from_slice(&color[1..]);
        }
        Some(raster)
    }

    /// Checks the header, then decodes pixels once on a worker. See error()
    /// for corrupt pixel data discovered after this function returns.
    #[cfg(feature = "png")]
    pub fn from_png(bytes: &[u8]) -> Result<Self, MediaError> {
        let (w, h) =
            image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png)
                .into_dimensions()
                .map_err(|_| MediaError::Format)?;
        pixel_count(w as usize, h as usize, MAX_RGBA_PIXELS)?;
        let image = Self::new(
            [w.into(), h.into()],
            Data::Png(Mutex::new(Some(bytes.to_vec()))),
        );
        let mut cache = image.0.cache.lock().unwrap();
        cache.last = Some(image.queue(&mut cache, [w as usize, h as usize]));
        drop(cache);
        Ok(image)
    }

    /// Reports a background conversion failure, including invalid PNG data.
    pub fn error(&self) -> Option<MediaError> {
        self.0
            .cache
            .lock()
            .unwrap()
            .last
            .as_ref()?
            .result
            .get()?
            .as_ref()
            .err()
            .copied()
    }

    /// Fits the image inside a nonzero pixel box, preserving aspect ratio.
    /// PNGs never enlarge. SVGs render at the fitted resolution. Clones
    /// share the requested resolutions until the image is dropped.
    ///
    /// The callback runs once on the image worker, even for cache hits and
    /// errors. Forward the result to your event loop without blocking here.
    pub fn raster(
        &self,
        [width, height]: [usize; 2],
        ready: impl FnOnce(Result<Raster, MediaError>) + Send + 'static,
    ) {
        // A caller's notification must not terminate the shared worker.
        let notify = move |result| {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ready(result)));
        };
        if width == 0 || height == 0 {
            background(move || notify(Err(MediaError::Dimensions)));
            return;
        }
        let [w, h] = self.0.size;
        let scale = (width as f64 / w).min(height as f64 / h);
        #[cfg(feature = "png")]
        let scale = if matches!(self.0.data, Data::Png(_)) {
            scale.min(1.)
        } else {
            scale
        };
        let size = [
            ((w * scale).round() as usize).clamp(1, width),
            ((h * scale).round() as usize).clamp(1, height),
        ];
        if let Err(error) = pixel_count(size[0], size[1], MAX_RGBA_PIXELS) {
            background(move || notify(Err(error)));
            return;
        }
        let mut cache = self.0.cache.lock().unwrap();
        let job = self.job(&mut cache, size);
        cache.requested.entry(size).or_insert_with(|| job.clone());
        drop(cache);
        // FIFO puts delivery after conversion, even if the last external
        // Image handle disappears before the worker picks up the job.
        let source = self.clone();
        background(move || {
            let result = job
                .result
                .get()
                .expect("conversion precedes delivery")
                .clone();
            drop(source);
            notify(result);
        });
    }

    fn queue(&self, cache: &mut Cache, size: [usize; 2]) -> Arc<Job> {
        let job = Arc::new(Job {
            size,
            result: OnceLock::new(),
            listeners: Mutex::default(),
        });
        cache.jobs.push(Arc::downgrade(&job));
        let source = Arc::downgrade(&self.0);
        let pending = Arc::downgrade(&job);
        background(move || {
            let (Some(src), Some(job)) = (source.upgrade(), pending.upgrade()) else {
                return;
            };
            let result = src.render(job.size);
            let mut cache = src.cache.lock().unwrap();
            if Arc::strong_count(&job) == 1 {
                // Retire the weak lookup before another request can acquire
                // the lock and pick up an abandoned, unfinished job.
                drop(job);
                return;
            }
            // A PNG thumbnail must never replace the single decoded original.
            if src.is_display_size(job.size) {
                if let Ok(pixels) = &result {
                    cache.preview = Some(pixels.clone());
                }
                cache.last = Some(job.clone());
            }
            job.result.set(result).unwrap();
            drop(cache);
            let listeners = std::mem::take(&mut *job.listeners.lock().unwrap());
            for wake in listeners {
                wake.request();
            }
        });
        job
    }

    fn job(&self, cache: &mut Cache, size: [usize; 2]) -> Arc<Job> {
        if let Some(job) = cache.requested.get(&size) {
            return job.clone();
        }
        cache.jobs.retain(|weak| weak.strong_count() > 0);
        cache
            .jobs
            .iter()
            .filter_map(Weak::upgrade)
            .find(|j| j.size == size)
            .unwrap_or_else(|| self.queue(cache, size))
    }

    fn resolve(&self, size: [usize; 2], wake: &RedrawHandle) -> (Arc<Job>, Option<Raster>) {
        let mut cache = self.0.cache.lock().unwrap();
        let job = self.job(&mut cache, size);
        let ready = |j: &Job| j.result.get().and_then(|r| r.as_ref().ok()).cloned();
        let raster = if job.result.get().is_some() {
            ready(&job).or_else(|| cache.preview.clone())
        } else {
            let mut listeners = job.listeners.lock().unwrap();
            if !listeners.iter().any(|w| w.same_window(wake)) {
                listeners.push(wake.clone());
            }
            cache.preview.clone()
        };
        (job, raster)
    }
}

fn background(task: impl FnOnce() + Send + 'static) {
    type Task = Box<dyn FnOnce() + Send>;
    static WORKER: OnceLock<mpsc::Sender<Task>> = OnceLock::new();
    let sender = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Task>();
        std::thread::spawn(move || {
            for task in rx {
                task();
            }
        });
        tx
    });
    sender.send(Box::new(task)).unwrap();
}

impl Source {
    fn is_display_size(&self, _size: [usize; 2]) -> bool {
        match &self.data {
            #[cfg(feature = "svg")]
            Data::Svg(_) => true,
            #[cfg(feature = "png")]
            Data::Png(_) => self.size == _size.map(|n| n as f64),
        }
    }

    fn render(&self, size: [usize; 2]) -> Result<Raster, MediaError> {
        #[cfg(feature = "png")]
        if !self.is_display_size(size) {
            // from_png enqueues the original before publishing the handle.
            let original = self.cache.lock().unwrap().last.clone().unwrap();
            let pixels = original.result.get().unwrap().as_ref().map_err(|e| *e)?;
            return thumbnail(pixels, size);
        }
        self.data.render(size)
    }
}

#[cfg(feature = "png")]
fn thumbnail(source: &Raster, [w, h]: [usize; 2]) -> Result<Raster, MediaError> {
    use image::{Rgba, RgbaImage, imageops};
    // Filter premultiplied color to avoid fringes from transparent pixels.
    let (width, height) = source.dimensions();
    let input = RgbaImage::from_fn(width as u32, height as u32, |x, y| {
        let i = (y as usize * width + x as usize) * 4;
        let p = &source.rgba()[i..i + 4];
        let a = u16::from(p[3]);
        let premultiply = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        Rgba([
            premultiply(p[0]),
            premultiply(p[1]),
            premultiply(p[2]),
            p[3],
        ])
    });
    let mut bytes =
        imageops::resize(&input, w as u32, h as u32, imageops::FilterType::Triangle).into_raw();
    unpremultiply(&mut bytes);
    Raster::from_rgba(w, h, bytes)
}

fn unpremultiply(bytes: &mut [u8]) {
    for pixel in bytes.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        if (1..255).contains(&alpha) {
            for c in &mut pixel[..3] {
                *c = ((u16::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
}

impl Data {
    fn render(&self, [w, h]: [usize; 2]) -> Result<Raster, MediaError> {
        pixel_count(w, h, MAX_RGBA_PIXELS)?;
        let bytes = match self {
            #[cfg(feature = "png")]
            Self::Png(data) => {
                let data = data.lock().unwrap().take().ok_or(MediaError::Format)?;
                image::load_from_memory_with_format(&data, image::ImageFormat::Png)
                    .map_err(|_| MediaError::Format)?
                    .into_rgba8()
                    .into_raw()
            }
            #[cfg(feature = "svg")]
            Self::Svg(tree) => {
                use resvg::tiny_skia::{Pixmap, Transform};
                let mut pixmap = Pixmap::new(w as u32, h as u32).ok_or(MediaError::Dimensions)?;
                let scale = Transform::from_scale(
                    w as f32 / tree.size().width(),
                    h as f32 / tree.size().height(),
                );
                resvg::render(tree, scale, &mut pixmap.as_mut());
                let mut bytes = pixmap.take();
                unpremultiply(&mut bytes);
                bytes
            }
        };
        Raster::from_rgba(w, h, bytes)
    }
}

impl Ui {
    /// An empty name marks a decorative image. Placement is independent of
    /// the resolution currently available to the native image view.
    pub fn image(&mut self, [x, y, w, h]: [i32; 4], image: &Image, fit: ImageFit, name: &str) {
        if w <= 0 || h <= 0 {
            return;
        }
        let [iw, ih] = image.0.size;
        let ratio = (w as f64 / iw).min(h as f64 / ih);
        let (pw, ph) = match fit {
            ImageFit::Stretch => (w, h),
            ImageFit::Contain => (
                ((iw * ratio).round() as i32).clamp(1, w),
                ((ih * ratio).round() as i32).clamp(1, h),
            ),
        };
        static EMPTY: OnceLock<Raster> = OnceLock::new();
        let mut raster = EMPTY
            .get_or_init(|| Raster::from_rgba(1, 1, vec![0; 4]).unwrap())
            .clone();
        raster.placement = Some(Placement {
            image: image.clone(),
            decorative: name.trim().is_empty(),
            job: None,
        });
        self.add(
            [x + (w - pw) / 2, y + (h - ph) / 2, pw, ph],
            name.trim(),
            Action::none(),
            Kind::Image(raster),
        );
    }

    #[doc(hidden)]
    pub fn resolve_images(&mut self, scale: f64, wake: &RedrawHandle) {
        for item in &mut self.items {
            let Kind::Image(raster) = &mut item.kind else {
                continue;
            };
            let Some(mut placement) = raster.placement.take() else {
                continue;
            };
            let [_, _, w, h] = item.rect;
            let size = [w, h].map(|n| (n as f64 * scale).round().max(1.) as usize);
            #[cfg(feature = "png")]
            let size = if matches!(placement.image.0.data, Data::Png(_)) {
                placement.image.0.size.map(|v| v as usize)
            } else {
                size
            };
            let (job, ready) = placement.image.resolve(size, wake);
            placement.job = Some(job);
            if let Some(ready) = ready {
                *raster = ready;
            }
            raster.placement = Some(placement);
        }
    }
}

#[cfg(all(test, feature = "svg", feature = "png"))]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[cfg(target_os = "linux")]
    #[test]
    fn symbolic_svg_preserves_coverage_and_defers_state_icons_to_gtk() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><path opacity="0.5" d="M0 0H1V2H0Z"/></svg>"#;
        let symbol = Image::symbolic_svg(svg, 4, 0x13598f).unwrap();
        assert_eq!(symbol.dimensions(), (4, 4));
        assert_eq!(symbol.pixel(0, 0), Some(0x13598f));
        assert!(matches!(symbol.rgba()[3], 127 | 128));
        assert_eq!(symbol.rgba()[15], 0);
        assert!(
            Image::symbolic_svg(&svg.replace("<path ", "<path class=\"error\" "), 4, 0).is_none()
        );
        assert!(Image::symbolic_svg(svg, 129, 0).is_none());
        assert!(Image::symbolic_svg("broken", 20, 0).is_none());
    }

    fn pixels(ui: &Ui) -> &Raster {
        let Kind::Image(raster) = &ui.items[0].kind else {
            panic!()
        };
        raster
    }

    fn show(image: &Image, rect: [i32; 4], scale: f64, wake: &RedrawHandle) -> Ui {
        let mut ui = Ui::default();
        ui.image(rect, image, ImageFit::Stretch, "Sun");
        ui.resolve_images(scale, wake);
        ui
    }

    fn request(image: &Image, size: [usize; 2]) -> mpsc::Receiver<Result<Raster, MediaError>> {
        let (tx, rx) = mpsc::channel();
        let caller = std::thread::current().id();
        image.raster(size, move |result| {
            assert_ne!(std::thread::current().id(), caller);
            tx.send(result).unwrap();
        });
        rx
    }

    fn receive(rx: mpsc::Receiver<Result<Raster, MediaError>>) -> Result<Raster, MediaError> {
        rx.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn raster_svg_shares_pending_and_completed_sizes_without_a_window() {
        let image = Image::from_svg(r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#).unwrap();
        let first = request(&image, [28, 28]);
        let second = request(&image.clone(), [28, 28]);
        let pixels = receive(first).unwrap();
        assert_eq!(pixels.dimensions(), (28, 14));
        assert_eq!(pixels.pixel(27, 13), Some(0xff0000));
        assert!(Arc::ptr_eq(
            &pixels.pixels,
            &receive(second).unwrap().pixels
        ));
        assert_eq!(
            receive(request(&image, [28, 5])).unwrap().dimensions(),
            (10, 5)
        );
        let repeat = receive(request(&image, [28, 28])).unwrap();
        assert!(Arc::ptr_eq(&pixels.pixels, &repeat.pixels));
        assert_eq!(
            receive(request(&image, [0, 12])),
            Err(MediaError::Dimensions)
        );
        let last = request(&image, [50, 50]);
        drop(image);
        assert_eq!(receive(last).unwrap().dimensions(), (50, 25));
    }

    #[test]
    fn raster_png_keeps_original_and_filters_alpha() {
        use image::ImageEncoder;
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                &[255, 0, 0, 255, 0, 0, 255, 0].repeat(72 * 18),
                72,
                36,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        let image = Image::from_png(&bytes).unwrap();
        let small = receive(request(&image, [28, 28])).unwrap();
        assert_eq!(small.dimensions(), (28, 14));
        assert!(
            small
                .rgba()
                .chunks_exact(4)
                .all(|p| p[..3] == [255, 0, 0] && p[3] > 0 && p[3] < 255)
        );
        let full = receive(request(&image, [144, 144])).unwrap();
        assert_eq!(full.dimensions(), (72, 36));
        assert_eq!(&full.rgba()[..8], &[255, 0, 0, 255, 0, 0, 255, 0]);
        let repeat = receive(request(&image, [28, 28])).unwrap();
        assert!(Arc::ptr_eq(&small.pixels, &repeat.pixels));
        let wake = RedrawHandle::from_scheduler(|| {});
        let ui = show(&image, [0, 0, 28, 28], 1., &wake);
        assert!(Arc::ptr_eq(&full.pixels, &pixels(&ui).pixels));
        let idat = bytes.windows(4).position(|b| b == b"IDAT").unwrap();
        bytes[idat + 4] ^= 1;
        let bad = Image::from_png(&bytes).unwrap();
        assert_eq!(receive(request(&bad, [28, 28])), Err(MediaError::Format));
    }

    #[test]
    fn svg_reuses_pixels_until_the_new_resolution_is_ready() {
        let img = Image::from_svg(r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#ff8000" fill-opacity=".5"/></svg>"##).unwrap();
        let (tx, rx) = mpsc::channel();
        let main = std::thread::current().id();
        let wake =
            RedrawHandle::from_scheduler(move || tx.send(std::thread::current().id()).unwrap());
        let mut ui = show(&img, [0, 0, 20, 10], 1., &wake);
        assert_ne!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), main);
        ui.resolve_images(1., &wake);
        let original = pixels(&ui);
        assert_eq!(original.dimensions(), (20, 10));
        assert_eq!(&original.rgba()[..4], &[255, 128, 0, 128]);
        let mut moved = show(&img, [6, 7, 20, 10], 1., &wake);
        assert!(Arc::ptr_eq(&original.pixels, &pixels(&moved).pixels));
        assert_eq!(moved.accessible_name(0), "Sun");
        assert!(!pixels(&moved).is_decoration());
        for (rect, scale) in [([40, 60, 30, 30], 1.), ([40, 60, 30, 30], 2.)] {
            let old = pixels(&moved).clone();
            moved = show(&img, rect, scale, &wake);
            assert_eq!(moved.items[0].rect, rect);
            assert!(Arc::ptr_eq(&old.pixels, &pixels(&moved).pixels));
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            moved.resolve_images(scale, &wake);
            assert_eq!(
                pixels(&moved).dimensions(),
                ((30. * scale) as usize, (30. * scale) as usize)
            );
        }
        let weak = Arc::downgrade(&original.pixels);
        drop(ui);
        assert!(weak.upgrade().is_none());
        let mut fitted = Ui::default();
        fitted.image([0, 0, 40, 40], &img, ImageFit::Contain, "");
        assert_eq!(fitted.items[0].rect, [0, 10, 40, 20]);
        assert!(pixels(&fitted).is_decoration());
    }

    #[test]
    fn png_decodes_once_across_sizes_and_reports_corruption() {
        use image::ImageEncoder;
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(&[1, 2, 3, 4], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        for corrupt in [false, true] {
            if corrupt {
                let data = bytes.windows(4).position(|b| b == b"IDAT").unwrap();
                bytes[data + 4] ^= 1;
            }
            let img = Image::from_png(&bytes).unwrap();
            let (tx, rx) = mpsc::channel();
            let wake = RedrawHandle::from_scheduler(move || tx.send(()).unwrap());
            let mut ui = show(&img, [1, 2, 20, 10], 1., &wake);
            if pixels(&ui).rgba() != [1, 2, 3, 4] && img.error().is_none() {
                rx.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            ui.resolve_images(1., &wake);
            if corrupt {
                assert_eq!(img.error(), Some(MediaError::Format));
                continue;
            }
            assert_eq!(pixels(&ui).rgba(), [1, 2, 3, 4]);
            let resized = show(&img, [5, 6, 80, 30], 2., &wake);
            assert!(Arc::ptr_eq(&pixels(&ui).pixels, &pixels(&resized).pixels));
        }
        assert!(Image::from_png(b"GIF89a").is_err());
        assert!(Image::from_svg("<svg").is_err());
    }
}

#[cfg(feature = "diagnostics")]
impl Ui {
    /// A snapshot has no window scheduler. Keep the placements alive until
    /// the worker completes, then read the final pixels before capturing.
    #[doc(hidden)]
    pub fn resolve_snapshot_images(&mut self, scale: f64) {
        let (tx, rx) = mpsc::channel();
        let wake = RedrawHandle::from_scheduler(move || {
            let _ = tx.send(());
        });
        self.resolve_images(scale, &wake);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        for item in &self.items {
            let Kind::Image(raster) = &item.kind else {
                continue;
            };
            let Some(job) = raster.placement.as_ref().and_then(|p| p.job.as_ref()) else {
                continue;
            };
            while job.result.get().is_none() {
                rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                    .expect("image worker timed out before capture");
            }
        }
        self.resolve_images(scale, &wake);
    }
}

#[cfg(all(test, feature = "svg", feature = "diagnostics"))]
#[test]
fn snapshot_waits_for_each_resolution_without_a_window_scheduler() {
    let art = Image::from_svg(r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="red"/></svg>"#).unwrap();
    let mut ui = Ui::default();
    for size in [10, 20, 10] {
        ui.image([0, 0, size, size], &art, ImageFit::Contain, "");
    }
    ui.resolve_snapshot_images(2.);
    for item in &ui.items {
        let Kind::Image(raster) = &item.kind else {
            panic!()
        };
        assert_eq!(raster.dimensions().0, item.rect[2] as usize * 2);
        assert_eq!(raster.pixel(0, 0), Some(0xff0000));
    }
}
