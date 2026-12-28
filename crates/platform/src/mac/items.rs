//! Vector icons, item opacity and indeterminate progress bars.
use super::{Host, Id, events, frames, images};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject as Obj;
use objc2_foundation::NSSize;
use onbit_core::{Kind, Ui, VectorIcon};
use std::ptr::null_mut;

/// Show an application icon in an image view as a template, which takes the
/// view's tint. The pixels are twice the point size, the densest Mac displays
/// have, so a move between displays needs nothing.
pub(super) unsafe fn vector_icon(view: Id, icon: VectorIcon, size: NSSize) {
    let pixels = |n: f64| (n * 2.).round() as i32;
    let Some(raster) = crate::vector::raster(icon, pixels(size.width), pixels(size.height), 0)
    else {
        return;
    };
    if let Some(image) = images::image(&raster) {
        let _: () = msg_send![&*image,setSize:size];
        let _: () = msg_send![&*image,setTemplate:true];
        let _: () = msg_send![view,setImage:&*image];
    }
}

/// Apply each item's opacity, also to views that an earlier render faded.
pub(super) unsafe fn fade(ui: &Ui, views: &[Id]) {
    for (index, &view) in views.iter().enumerate() {
        let wanted = ui.item_opacity(index);
        let current: f64 = msg_send![view, alphaValue];
        if current != wanted {
            let _: () = msg_send![view,setAlphaValue:wanted];
        }
    }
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
