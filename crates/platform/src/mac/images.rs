use super::{Id, decoration, make_icon, ns};
use objc2::rc::Retained;
use objc2::runtime::AnyObject as Obj;
use objc2::{class, msg_send};
use objc2_foundation::{NSRect, NSSize};
use onbit_core::media::Raster;
use std::ptr::null_mut;

pub(super) unsafe fn create(rect: NSRect, raster: &Raster, name: &str) -> Id {
    let view = make_icon(decoration(true), rect);
    if let Some(image) = image(raster) {
        let _: () = msg_send![view, setImage:&*image];
        let scaling = if raster.fits_frame() {
            1_usize
        } else {
            3_usize
        };
        let _: () = msg_send![view, setImageScaling:scaling];
    }
    if raster.is_decoration() {
        // The cell of an image view is what screen readers see.
        let cell: Id = msg_send![view, cell];
        for element in [view, cell] {
            let _: () = msg_send![element, setAccessibilityElement:false];
        }
    }
    if !name.is_empty() {
        let cell: Id = msg_send![view, cell];
        for element in [view, cell] {
            let _: () = msg_send![element, setAccessibilityLabel:&*ns(name)];
        }
    }
    view
}

pub(super) unsafe fn image(raster: &Raster) -> Option<Retained<Obj>> {
    let (width, height) = raster.dimensions();
    let color_space = ns("NSCalibratedRGBColorSpace");
    let alloc: Id = msg_send![class!(NSBitmapImageRep), alloc];
    let bitmap: Id = msg_send![alloc,
        initWithBitmapDataPlanes:null_mut::<*mut u8>(),
        pixelsWide:width as isize,
        pixelsHigh:height as isize,
        bitsPerSample:8_isize,
        samplesPerPixel:4_isize,
        hasAlpha:true,
        isPlanar:false,
        colorSpaceName:&*color_space,
        bitmapFormat:2_usize, // NSBitmapFormatAlphaNonpremultiplied
        bytesPerRow:(width * 4) as isize,
        bitsPerPixel:32_isize
    ];
    if bitmap.is_null() {
        return None;
    }
    let mut result = None;
    let pixels: *mut u8 = msg_send![bitmap, bitmapData];
    if !pixels.is_null() {
        pixels.copy_from_nonoverlapping(raster.rgba().as_ptr(), raster.rgba().len());
        let dimensions = NSSize::new(width as f64, height as f64);
        let alloc: Id = msg_send![class!(NSImage), alloc];
        let image: Id = msg_send![alloc, initWithSize:dimensions];
        if !image.is_null() {
            let _: () = msg_send![image, addRepresentation:bitmap];
            result = Retained::from_raw(image);
        }
    }
    let _: () = msg_send![bitmap, release];
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::rc::autoreleasepool;
    use objc2_foundation::NSPoint;

    #[test]
    fn resizing_keeps_the_image_view_and_bitmap() {
        use std::{cell::Cell, rc::Rc};
        let size = Rc::new(Cell::new(20));
        let raster = Raster::from_rgb(1, 1, vec![0x123456]).unwrap();
        let model = crate::image_test::Picture(size.clone(), raster);
        crate::mac::scroll::tests::with_app(Box::new(model), |run| {
            run(&mut |host| unsafe {
                let view = host.views[0];
                let image: Retained<Obj> = msg_send![view, image];
                let created = host.created;
                for n in [80, 16, 120, 20] {
                    size.set(n);
                    host.render();
                    assert_eq!(host.created - created, 0);
                    assert_eq!(host.views[0], view);
                    let current: Id = msg_send![view, image];
                    assert_eq!(current.cast_const(), Retained::as_ptr(&image));
                    let frame: NSRect = msg_send![view, frame];
                    assert_eq!(frame, crate::mac::appkit_frame([n; 4], 300));
                }
            });
        });
    }

    #[test]
    fn decorations_are_not_accessibility_elements() {
        let mut ui = onbit_core::Ui::default();
        ui.dashed_border([0, 0, 40, 20], onbit_core::Fill::Line, 4, 1);
        autoreleasepool(|_| unsafe {
            for item in &ui.items {
                let onbit_core::Kind::Image(raster) = &item.kind else {
                    continue;
                };
                let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(40., 20.));
                let view = create(rect, raster, "");
                let cell: Id = msg_send![view, cell];
                for element in [view, cell] {
                    let exposed: bool = msg_send![element, isAccessibilityElement];
                    assert!(!exposed);
                }
            }
        });
    }
}
