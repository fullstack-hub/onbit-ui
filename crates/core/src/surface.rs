//! Regions that an application draws itself, inside a native child view.
use crate::{Action, Kind, Ui};
use std::{ffi::c_void, ptr::NonNull};

/// An unowned native object, usable only on the window thread.
///
/// A surface handle is valid from [`SurfaceEvent::Created`] until the
/// application returns from [`SurfaceEvent::Removed`]. A window handle is valid
/// from `Application::native_window(Some(_))` until the application returns from
/// `Application::native_window(None)`. Retaining the object does not extend
/// this period, because Onbit detaches or destroys it afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeHandle {
    /// A layer-backed `NSView *` for a surface, an `NSWindow *` for a window.
    AppKit(NonNull<c_void>),
    /// A child or top-level `HWND`.
    Win32(NonNull<c_void>),
    /// A `GtkDrawingArea *` for a surface, a `GtkWindow *` for a window.
    Gtk(NonNull<c_void>),
}

/// Changes to a surface, in delivery order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceEvent {
    /// The view is in the window's hierarchy. It starts out hidden.
    Created,
    /// The size in logical units and the number of physical pixels per unit.
    /// Round `width * scale` and `height * scale` for the drawable size.
    Resized { width: i32, height: i32, scale: f64 },
    /// Whether the surface has an area in a window that is neither hidden nor
    /// minimized. Being covered by another window does not change it.
    Visible(bool),
    /// Last use of the handle. Stop drawing on every thread and release swap
    /// chains, layers and contexts before returning.
    Removed,
}

impl Ui {
    /// Reserve `rect` for the application's own drawing. The native view is kept
    /// while the name stays the same, wherever it moves. An empty rectangle hides
    /// it. Names are unique within a view, and a repeated name is ignored.
    ///
    /// Items added later appear above the surface.
    pub fn native_surface(&mut self, rect: [i32; 4], name: impl Into<String>) {
        let kind = Kind::NativeSurface(name.into());
        if self.items.iter().all(|item| item.kind != kind) {
            self.add(rect, "", Action::none(), kind);
        }
    }
}

#[test]
fn names_identify_surfaces_across_moves() {
    let mut old = Ui::default();
    old.panel([0, 0, 800, 600], crate::Fill::Card, 0);
    old.native_surface([0, 0, 800, 600], "main");
    old.native_surface([20, 20, 160, 90], "small");
    old.native_surface([0, 0, 1, 1], "main");
    assert_eq!(old.items.len(), 3);

    let mut new = Ui::default();
    new.native_surface([500, 20, 160, 90], "small");
    new.native_surface([0, 40, 800, 560], "main");
    new.native_surface([0, 0, 10, 10], "other");
    assert_eq!(new.reuse_from(&old), [Some(2), Some(1), None]);
}
