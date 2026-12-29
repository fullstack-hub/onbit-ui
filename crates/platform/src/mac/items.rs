//! Native and vector icons and indeterminate progress bars.
use super::{Host, Id, events, frames, images};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject as Obj;
use objc2_foundation::NSSize;
use onbit_core::{Kind, VectorIcon};
use std::{cell::RefCell, collections::VecDeque, ptr::null_mut};

// The image is immutable after creation. Each NSImageView applies its own
// tint and scaling. The tray mutates its symbol and uses a separate image.
#[derive(PartialEq)]
enum Template {
    Symbol(Box<str>),
    Vector(VectorIcon, NSSize),
}

const LIMIT: usize = 64;
thread_local! {
    static TEMPLATES: RefCell<VecDeque<(Template, Retained<Obj>)>> = const { RefCell::new(VecDeque::new()) };
}

fn template(
    key: Template,
    create: impl FnOnce() -> Option<Retained<Obj>>,
) -> Option<Retained<Obj>> {
    if let Some(image) = TEMPLATES.with_borrow(|cache| {
        cache
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, image)| image.clone())
    }) {
        return Some(image);
    }
    let image = create()?;
    TEMPLATES.with_borrow_mut(|cache| {
        if cache.len() == LIMIT {
            cache.pop_front();
        }
        cache.push_back((key, image.clone()));
    });
    Some(image)
}

pub(super) unsafe fn symbol_image(name: &str) -> Option<Retained<Obj>> {
    let load = || Retained::retain(super::platform_symbol(name));
    if name.len() > 128 {
        return load();
    }
    template(Template::Symbol(name.into()), load)
}

/// Show an application icon in an image view as a template, which takes the
/// view's tint. The pixels are twice the point size, the densest Mac displays
/// have, so a move between displays needs nothing.
pub(super) unsafe fn vector_icon(view: Id, icon: VectorIcon, size: NSSize) {
    let pixels = |n: f64| (n * 2.).round() as i32;
    let width = pixels(size.width);
    let height = pixels(size.height);
    let create = || {
        let raster = crate::vector::raster(icon, width, height, 0)?;
        let image = images::image(&raster)?;
        let _: () = msg_send![&*image,setSize:size];
        let _: () = msg_send![&*image,setTemplate:true];
        Some(image)
    };
    // Keep at most 64 KiB of vector pixels per entry.
    let image = if width.saturating_mul(height) <= 128 * 128 {
        template(Template::Vector(icon, size), create)
    } else {
        create()
    };
    // A reused view must also forget its old image on raster failure.
    let _: () = msg_send![view,setImage:image.as_deref()];
}

/// AppKit animates an indeterminate bar by itself until told to stop, so it is
/// stopped for a hidden window, under reduced motion and when it leaves.
pub(super) unsafe fn animate_progress(host: &mut Host) {
    let mut wanted: Vec<Id> = host
        .ui
        .items
        .iter()
        .zip(&host.views)
        .filter(|(item, _)| item.kind == Kind::IndeterminateProgress)
        .map(|(_, &view)| view)
        .collect();
    if !wanted.is_empty() && (!events::shown(host.window) || frames::reduced_motion()) {
        wanted.clear();
    }
    host.busy.retain(|view| {
        let keep = wanted.contains(&Retained::as_ptr(view).cast_mut());
        if !keep {
            let _: () = msg_send![&**view,stopAnimation:null_mut::<Obj>()];
        }
        keep
    });
    for view in wanted {
        if host
            .busy
            .iter()
            .all(|held| Retained::as_ptr(held).cast_mut() != view)
            && let Some(held) = Retained::retain(view)
        {
            let _: () = msg_send![view,startAnimation:null_mut::<Obj>()];
            host.busy.push(held);
        }
    }
}

/// A bar for [`Kind::IndeterminateProgress`].
pub(super) unsafe fn progress_bar(view: Id) {
    let _: () = msg_send![view,setIndeterminate:true];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::{class, color, decoration, frame, make_icon, set_symbol};
    use objc2::rc::autoreleasepool;
    use onbit_core::VectorPath;

    const TRIANGLE: VectorIcon = VectorIcon {
        view_box: [0., 0., 24., 24.],
        paths: &[VectorPath::fill("M7 4.5v15l12-7.5z")],
    };

    #[test]
    fn same_icon_shares_the_image_and_keeps_each_views_tint() {
        autoreleasepool(|_| unsafe {
            let _: Id = msg_send![class!(NSApplication), sharedApplication];
            let rect = frame(0., 0., 24., 24.);
            let a = make_icon(decoration(true), rect);
            let b = make_icon(decoration(true), rect);
            let image = |v: Id| -> Id { msg_send![v, image] };
            set_symbol(a, "folder");
            set_symbol(b, "folder");
            assert!(!image(a).is_null());
            assert_eq!(image(a), image(b));
            set_symbol(b, "doc");
            assert_ne!(image(a), image(b));
            set_symbol(b, "onbit.missing.symbol");
            assert_eq!(
                image(b),
                Retained::as_ptr(&symbol_image("questionmark.circle").unwrap()).cast_mut()
            );
            vector_icon(a, TRIANGLE, rect.size);
            vector_icon(b, TRIANGLE, rect.size);
            assert!(!image(a).is_null());
            assert_eq!(image(a), image(b));
            let _: () = msg_send![a,setContentTintColor:color(0xff0000)];
            let _: () = msg_send![b,setContentTintColor:color(0x00ff00)];
            for (view, rgb) in [(a, 0xff0000), (b, 0x00ff00)] {
                let tint: Id = msg_send![view, contentTintColor];
                let matches: bool = msg_send![tint,isEqual:color(rgb)];
                assert!(matches);
            }
            let is_template: bool = msg_send![image(b), isTemplate];
            assert!(is_template);
            assert_eq!(image(a), image(b));
            vector_icon(b, TRIANGLE, NSSize::new(18., 18.));
            assert_ne!(image(a), image(b));
            let size: NSSize = msg_send![image(a), size];
            assert_eq!(size, rect.size);
        });
    }

    #[test]
    fn vector_cache_is_bounded_and_skips_large_or_invalid_images() {
        autoreleasepool(|_| unsafe {
            let _: Id = msg_send![class!(NSApplication), sharedApplication];
            let view = make_icon(decoration(true), frame(0., 0., 24., 24.));
            let len = || TEMPLATES.with_borrow(|c| c.len());
            TEMPLATES.with_borrow_mut(|c| c.clear());
            vector_icon(view, TRIANGLE, NSSize::new(0., 24.));
            assert_eq!(len(), 0);
            vector_icon(view, TRIANGLE, NSSize::new(65., 65.));
            let image: Id = msg_send![view, image];
            assert!(!image.is_null());
            assert_eq!(len(), 0);
            for i in 1..=LIMIT + 1 {
                vector_icon(view, TRIANGLE, NSSize::new(i as f64, 16.));
            }
            assert_eq!(len(), LIMIT);
            TEMPLATES.with_borrow(|cache| {
                assert!(matches!(
                    cache.front().unwrap().0, Template::Vector(_,size) if size.width==2.
                ))
            });
        });
    }
}
