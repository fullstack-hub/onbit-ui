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

    fn queue(&self, cache: &mut Cache, size: [usize; 2]) -> Arc<Job> {
        type Work = (Weak<Source>, Weak<Job>);
        static WORKER: OnceLock<mpsc::Sender<Work>> = OnceLock::new();
        let sender = WORKER.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Work>();
            std::thread::spawn(move || {
                for (src, pending) in rx {
                    let (Some(src), Some(job)) = (src.upgrade(), pending.upgrade()) else {
                        continue;
                    };
                    let result = src.data.render(job.size);
                    // Do not evict the current preview for a discarded resize.
                    let mut cache = src.cache.lock().unwrap();
                    if Arc::strong_count(&job) == 1 {
                        continue;
                    }
                    if let Ok(pixels) = &result {
                        cache.preview = Some(pixels.clone());
                    }
                    job.result.set(result).unwrap();
                    cache.last = Some(job.clone());
                    drop(cache);
                    let listeners = std::mem::take(&mut *job.listeners.lock().unwrap());
                    for wake in listeners {
                        wake.request();
                    }
                }
            });
            tx
        });
        let job = Arc::new(Job {
            size,
            result: OnceLock::new(),
            listeners: Mutex::default(),
        });
        cache.jobs.push(Arc::downgrade(&job));
        sender
            .send((Arc::downgrade(&self.0), Arc::downgrade(&job)))
            .unwrap();
        job
    }

    fn resolve(&self, size: [usize; 2], wake: &RedrawHandle) -> (Arc<Job>, Option<Raster>) {
        let mut cache = self.0.cache.lock().unwrap();
        cache.jobs.retain(|weak| weak.strong_count() > 0);
        let job = cache
            .jobs
            .iter()
            .filter_map(Weak::upgrade)
            .find(|j| j.size == size)
            .unwrap_or_else(|| self.queue(&mut cache, size));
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
                for pixel in bytes.chunks_exact_mut(4) {
                    let alpha = u16::from(pixel[3]);
                    if (1..255).contains(&alpha) {
                        for c in &mut pixel[..3] {
                            *c = ((u16::from(*c) * 255 + alpha / 2) / alpha) as u8;
                        }
                    }
                }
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
