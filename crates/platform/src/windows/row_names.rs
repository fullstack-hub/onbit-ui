//! Keep owner-drawn button names queryable during updates and scrolling.
//! A WM_SETTEXT on each native button also repaints the button. Answer the
//! text messages synchronously and commit the backing captions once at rest.
//! Native accessibility queries and focus commit the caption immediately.
use super::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};

pub(super) const TIMER: usize = 0x4e49;
struct Name {
    area: HWND,
    wide: Vec<u16>,
}
thread_local! {
    static NAMES: RefCell<HashMap<usize, Name>> = RefCell::default();
}

unsafe fn take(hwnd: HWND) -> Option<Name> {
    let name = NAMES.with_borrow_mut(|all| all.remove(&(hwnd as usize)))?;
    RemoveWindowSubclass(hwnd, Some(caption), TIMER);
    Some(name)
}

// The owner-drawn button is already invalidated. BUTTON's WM_SETTEXT would
// also synchronously ask the parent to draw while it is still mounting,
// scheduling a retry. Store the native caption without that second draw.
unsafe fn store(hwnd: HWND, wide: &[u16]) -> bool {
    if DefWindowProcW(hwnd, WM_SETTEXT, 0, wide.as_ptr() as isize) != 0 {
        true
    } else {
        SetWindowTextW(hwnd, wide.as_ptr());
        false
    }
}

pub(super) unsafe fn set_now(hwnd: HWND, label: &str) {
    take(hwnd);
    if store(hwnd, &wide(label))
        && windows::Win32::UI::Accessibility::IsWinEventHookInstalled(EVENT_OBJECT_NAMECHANGE)
            .as_bool()
    {
        notify_name(hwnd);
    }
}

unsafe fn notify_name(hwnd: HWND) {
    windows::Win32::UI::Accessibility::NotifyWinEvent(
        EVENT_OBJECT_NAMECHANGE,
        ComWindow(hwnd),
        OBJID_CLIENT,
        0,
    );
}

unsafe fn commit(hwnd: HWND) {
    if let Some(name) = take(hwnd) {
        store(hwnd, &name.wide);
    }
}
pub(super) unsafe fn flush(area: HWND) {
    KillTimer(area, TIMER);
    let rows: Vec<_> = NAMES.with_borrow(|all| {
        all.iter()
            .filter_map(|(&hwnd, n)| (n.area == area).then_some(hwnd as HWND))
            .collect()
    });
    for hwnd in rows {
        commit(hwnd);
    }
}

pub(super) struct Batch {
    area: HWND,
    defer: bool,
    notify: bool,
}

impl Batch {
    pub(super) unsafe fn new(area: HWND, reorder: bool) -> Self {
        Self {
            area,
            defer: SetTimer(area, TIMER, 80, None) != 0,
            notify: !reorder
                && windows::Win32::UI::Accessibility::IsWinEventHookInstalled(
                    EVENT_OBJECT_NAMECHANGE,
                )
                .as_bool(),
        }
    }

    pub(super) unsafe fn set(&self, hwnd: HWND, label: &str) {
        if update(self.area, hwnd, label, self.defer) && self.notify {
            notify_name(hwnd);
        }
    }
}

pub(super) unsafe fn update(area: HWND, hwnd: HWND, label: &str, defer: bool) -> bool {
    if defer
        && NAMES.with_borrow_mut(|all| {
            let Some(current) = all.get_mut(&(hwnd as usize)) else {
                return false;
            };
            current.area = area;
            current.wide.clear();
            current.wide.extend(label.encode_utf16());
            current.wide.push(0);
            true
        })
    {
        return true;
    }
    let name = wide(label);
    if defer && SetWindowSubclass(hwnd, Some(caption), TIMER, 0) != 0 {
        NAMES.with_borrow_mut(|all| all.insert(hwnd as usize, Name { area, wide: name }));
        true
    } else {
        SetWindowTextW(hwnd, name.as_ptr());
        false
    }
}

unsafe extern "system" fn caption(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_GETTEXT | WM_GETTEXTLENGTH => {
            let result = NAMES.with_borrow(|all| {
                let label = &all.get(&(hwnd as usize))?.wide;
                if msg == WM_GETTEXTLENGTH {
                    return Some((label.len() - 1) as LRESULT);
                }
                if wp == 0 || lp == 0 {
                    return Some(0);
                }
                let count = (label.len() - 1).min(wp - 1);
                let dst = lp as *mut u16;
                std::ptr::copy_nonoverlapping(label.as_ptr(), dst, count);
                *dst.add(count) = 0;
                Some(count as LRESULT)
            });
            if let Some(n) = result {
                return n;
            }
        }
        WM_SETTEXT | WM_NCDESTROY => {
            take(hwnd);
        }
        WM_GETOBJECT | WM_SETFOCUS => commit(hwnd),
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}
