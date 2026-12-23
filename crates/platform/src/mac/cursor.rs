//! The requested shape replaces AppKit's cursor rectangles while the pointer
//! is inside a region, and hands them back outside it.
use super::*;
use std::cell::Cell;

thread_local! {
    // NSCursor is application wide, so only one window can override it.
    static OVERRIDDEN: Cell<usize> = const { Cell::new(0) };
    static CUSTOM: RefCell<Option<(CursorImage,Retained<Obj>)>> = const { RefCell::new(None) };
}

pub(super) unsafe fn apply(window: Id, root: Id, ui: &Ui, (width, height): (i32, i32)) {
    if ui.cursors.is_empty() && OVERRIDDEN.get() == 0 {
        return;
    }
    let key: bool = msg_send![window, isKeyWindow];
    let wanted = (key && !root.is_null())
        .then(|| {
            let location: NSPoint = msg_send![window, mouseLocationOutsideOfEventStream];
            let point: NSPoint = msg_send![root, convertPoint:location,fromView:null_mut::<Obj>()];
            let x = point.x.floor() as i32;
            let y = (f64::from(height) - point.y).floor() as i32;
            (x >= 0 && x < width && y >= 0 && y < height)
                .then(|| ui.cursor_with_image_at(x, y))
                .flatten()
        })
        .flatten();
    let Some((cursor, bitmap)) = wanted else {
        release(window);
        return;
    };
    if OVERRIDDEN.get() != window as usize {
        release(OVERRIDDEN.get() as Id);
        OVERRIDDEN.set(window as usize);
        let _: () = msg_send![window, disableCursorRects];
    }
    let bitmap = bitmap.or_else(|| match cursor {
        Cursor::Move | Cursor::Help | Cursor::Wait | Cursor::Progress => {
            crate::cursor_shapes::alternative(cursor)
        }
        _ => None,
    });
    if let Some(custom) = bitmap.and_then(|image| image_cursor(image)) {
        let _: () = msg_send![&*custom, set];
    } else {
        let native = native(cursor);
        let _: () = msg_send![native, set];
        CUSTOM.with(|cache| cache.take());
    }
}

pub(super) unsafe fn release(window: Id) {
    if window.is_null() || OVERRIDDEN.get() != window as usize {
        return;
    }
    OVERRIDDEN.set(0);
    let _: () = msg_send![window, enableCursorRects];
    let view: Id = msg_send![window, contentView];
    if !view.is_null() {
        let _: () = msg_send![window,invalidateCursorRectsForView:view];
    }
    let arrow: Id = msg_send![class!(NSCursor), arrowCursor];
    let _: () = msg_send![arrow, set];
    CUSTOM.with(|cache| cache.take());
}

unsafe fn image_cursor(bitmap: &CursorImage) -> Option<Retained<Obj>> {
    if let Some(cursor) = CUSTOM.with(|cache| {
        cache
            .borrow()
            .as_ref()
            .filter(|(previous, _)| previous == bitmap)
            .map(|(_, cursor)| cursor.clone())
    }) {
        return Some(cursor);
    }
    let image = images::image(bitmap.raster())?;
    let [w, h] = bitmap.size().map(f64::from);
    let [x, y] = bitmap.hotspot().map(f64::from);
    // NSCursor expects the hotspot in points from the top left of the image.
    let _: () = msg_send![&*image,setSize:NSSize::new(w,h)];
    let alloc: Id = msg_send![class!(NSCursor), alloc];
    let cursor: Id = msg_send![alloc,initWithImage:&*image,hotSpot:NSPoint::new(x,y)];
    let cursor = Retained::from_raw(cursor)?;
    CUSTOM.with(|cache| cache.replace(Some((bitmap.clone(), cursor.clone()))));
    Some(cursor)
}

unsafe fn native(cursor: Cursor) -> Id {
    let class = class!(NSCursor);
    match cursor {
        Cursor::Default => msg_send![class, arrowCursor],
        Cursor::Pointer => msg_send![class, pointingHandCursor],
        Cursor::Text => msg_send![class, IBeamCursor],
        Cursor::VerticalText => msg_send![class, IBeamCursorForVerticalLayout],
        Cursor::Move => msg_send![class, openHandCursor],
        Cursor::Copy => msg_send![class, dragCopyCursor],
        Cursor::Alias => msg_send![class, dragLinkCursor],
        Cursor::ContextMenu => msg_send![class, contextualMenuCursor],
        Cursor::Help | Cursor::Progress | Cursor::Wait => msg_send![class, arrowCursor],
        Cursor::NoDrop => msg_send![class, operationNotAllowedCursor],
        Cursor::ResizeUp => msg_send![class, resizeUpCursor],
        Cursor::ResizeDown => msg_send![class, resizeDownCursor],
        Cursor::ResizeLeft => msg_send![class, resizeLeftCursor],
        Cursor::ResizeRight => msg_send![class, resizeRightCursor],
        Cursor::ResizeHorizontal => msg_send![class, resizeLeftRightCursor],
        Cursor::ResizeVertical => msg_send![class, resizeUpDownCursor],
        // NSCursorFrameResizePosition: top 1, left 2, right 8.
        Cursor::ResizeNwse => diagonal(1 | 2),
        Cursor::ResizeNesw => diagonal(1 | 8),
        Cursor::Crosshair => msg_send![class, crosshairCursor],
        Cursor::Grab => msg_send![class, openHandCursor],
        Cursor::Grabbing => msg_send![class, closedHandCursor],
        Cursor::NotAllowed => msg_send![class, operationNotAllowedCursor],
        Cursor::Hidden => invisible(),
    }
}

// The public diagonal shapes arrived in macOS 15.
unsafe fn diagonal(position: usize) -> Id {
    let class = class!(NSCursor);
    let selector = sel!(frameResizeCursorFromPosition:inDirections:);
    let available: bool = msg_send![class, respondsToSelector: selector];
    if available {
        msg_send![class, frameResizeCursorFromPosition:position,inDirections:3_usize]
    } else {
        msg_send![class, arrowCursor]
    }
}

// A transparent image needs no balancing calls, unlike NSCursor's hide count.
unsafe fn invisible() -> Id {
    thread_local! {
        static INVISIBLE: std::cell::OnceCell<Retained<Obj>> = const { std::cell::OnceCell::new() };
    }
    INVISIBLE.with(|cell| {
        let cursor = cell.get_or_init(|| {
            let raster = media::Raster::from_rgba(16, 16, vec![0; 16 * 16 * 4]).expect("raster");
            let image = images::image(&raster).expect("transparent cursor image");
            let alloc: Id = msg_send![class!(NSCursor), alloc];
            let cursor: Id = msg_send![alloc,initWithImage:&*image,hotSpot:NSPoint::new(0., 0.)];
            Retained::from_raw(cursor).expect("NSCursor")
        });
        Retained::as_ptr(cursor).cast_mut()
    })
}
