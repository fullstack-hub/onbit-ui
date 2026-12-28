use super::{Id, decoration, make_icon, ns};
use objc2::rc::Retained;
use objc2::runtime::AnyObject as Obj;
use objc2::{class, msg_send};
use objc2_foundation::{NSRect, NSSize};
use onbit_core::media::Raster;
use std::ptr::null_mut;

pub(super) unsafe fn create(rect: NSRect, raster: &Raster) -> Id {
    let view = make_icon(decoration(true), rect);
    if let Some(image) = image(raster) {
        let _: () = msg_send![view, setImage:&*image];
        let _: () = msg_send![view, setImageScaling:3_usize]; // NSImageScaleProportionallyUpOrDown
    }
    if raster.is_decoration() {
        // The cell of an image view is what screen readers see.
        let cell: Id = msg_send![view, cell];
        for element in [view, cell] {
            let _: () = msg_send![element, setAccessibilityElement:false];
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
    fn decorations_are_not_accessibility_elements() {
        let mut ui = onbit_core::Ui::default();
        ui.dashed_border([0, 0, 40, 20], onbit_core::Fill::Line, 4, 1);
        autoreleasepool(|_| unsafe {
            for item in &ui.items {
                let onbit_core::Kind::Image(raster) = &item.kind else {
                    continue;
                };
                let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(40., 20.));
                let view = create(rect, raster);
                let cell: Id = msg_send![view, cell];
                for element in [view, cell] {
                    let exposed: bool = msg_send![element, isAccessibilityElement];
                    assert!(!exposed);
                }
            }
        });
    }
}
