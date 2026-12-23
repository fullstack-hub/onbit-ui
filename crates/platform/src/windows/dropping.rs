//! An OLE drop target on the top level window. Surfaces and controls pass the
//! drag to it.
use super::*;
use std::{cell::Cell, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::Win32::{
    Foundation::{HWND as ComHwnd, POINTL},
    System::{
        Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL},
        Ole::{
            CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
            OleInitialize, OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
        },
        SystemServices::MODIFIERKEYS_FLAGS,
    },
};
use windows_core::Ref;
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

const REGISTERED: Field<Cell<bool>> = Field::new(|state| &state.drop_target);

pub(super) unsafe fn register(hwnd: HWND) {
    if OleInitialize(None).is_err() {
        return;
    }
    let target: IDropTarget = Target { hwnd }.into();
    if RegisterDragDrop(ComHwnd(hwnd), &target).is_ok() {
        REGISTERED.with(|registered| registered.set(true));
    } else {
        OleUninitialize();
    }
}

pub(super) unsafe fn revoke(hwnd: HWND) {
    if REGISTERED.with(|registered| registered.replace(false)) {
        let _ = RevokeDragDrop(ComHwnd(hwnd));
        OleUninitialize();
    }
}

#[windows::core::implement(IDropTarget)]
struct Target {
    hwnd: HWND,
}

impl Target {
    /// Run one step with the model and the client position, then render.
    fn deliver(
        &self,
        screen: Option<&POINTL>,
        step: impl FnOnce(&mut dyn Application, (f64, f64)) -> crate::drag::Reply,
    ) -> bool {
        let hwnd = self.hwnd;
        WINDOWS.with(|windows| {
            let Some(id) = windows.id_for_native(hwnd as usize) else {
                return false;
            };
            windows
                .scope(id, || {
                    HOST.with(|slot| {
                        let Ok(mut slot) = slot.try_borrow_mut() else {
                            return false;
                        };
                        let Some(host) = slot.as_mut() else {
                            return false;
                        };
                        unsafe {
                            let previous =
                                SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
                            let mut point = POINT::default();
                            if let Some(screen) = screen {
                                point = POINT {
                                    x: screen.x,
                                    y: screen.y,
                                };
                                ScreenToClient(hwnd, &mut point);
                            }
                            let at = (
                                f64::from(point.x) / host.scale,
                                f64::from(point.y) / host.scale,
                            );
                            let reply = step(&mut **host.app.get_mut(), at);
                            if reply.delivered {
                                host.render(hwnd);
                            }
                            if !previous.is_null() {
                                SetThreadDpiAwarenessContext(previous);
                            }
                            reply.accepted
                        }
                    })
                })
                .unwrap_or(false)
        })
    }
}

fn paths(data: Ref<'_, IDataObject>) -> Vec<PathBuf> {
    let Some(data) = data.as_ref() else {
        return Vec::new();
    };
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    unsafe {
        let Ok(mut medium) = data.GetData(&format) else {
            return Vec::new();
        };
        let drop = medium.u.hGlobal.0 as HDROP;
        let count = DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0);
        let paths = (0..count)
            .filter_map(|index| {
                let length = DragQueryFileW(drop, index, std::ptr::null_mut(), 0);
                let mut name = vec![0; length as usize + 1];
                let used = DragQueryFileW(drop, index, name.as_mut_ptr(), length + 1) as usize;
                (used > 0).then(|| std::ffi::OsString::from_wide(&name[..used]).into())
            })
            .collect();
        ReleaseStgMedium(&mut medium);
        paths
    }
}

unsafe fn answer(effect: *mut DROPEFFECT, accepted: bool) {
    if let Some(effect) = effect.as_mut() {
        // The source lists what it allows. Files are only ever copied.
        *effect = if accepted && effect.0 & DROPEFFECT_COPY.0 != 0 {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let paths = paths(data);
        let accepted = self.deliver(Some(point), |model, at| {
            crate::drag::enter(model, at, paths)
        });
        unsafe { answer(effect, accepted) };
        Ok(())
    }
    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let accepted = self.deliver(Some(point), crate::drag::motion);
        unsafe { answer(effect, accepted) };
        Ok(())
    }
    fn DragLeave(&self) -> windows_core::Result<()> {
        self.deliver(None, |model, _| crate::drag::leave(model));
        Ok(())
    }
    fn Drop(
        &self,
        _: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let accepted = self.deliver(Some(point), crate::drag::drop);
        unsafe { answer(effect, accepted) };
        Ok(())
    }
}
