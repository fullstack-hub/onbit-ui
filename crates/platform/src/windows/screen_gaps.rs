//! Read-only text, picker keys, minimizing and the dialog role.
use super::*;
use onbit_core::{SelectKey, SelectStep};
use windows::Win32::{
    System::{
        Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        Variant::VARIANT,
    },
    UI::Accessibility::{
        CLSID_AccPropServices, IAccPropServices, IsDialog_Property_GUID, PROPID_ACC_ROLE,
        ROLE_SYSTEM_DIALOG,
    },
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_DOWN, VK_END, VK_HOME, VK_MENU, VK_SHIFT,
};

const EM_SETREADONLY: u32 = 0x00cf;
const ES_READONLY: u32 = 0x0800;

/// Both the edit control and Rich Edit report the state to screen readers.
pub(super) unsafe fn sync_read_only(host: &Host, old: &Ui) {
    if host.ui.read_only.is_empty() && old.read_only.is_empty() {
        return;
    }
    for child in &host.children {
        if !matches!(
            host.ui.items[child.index].kind,
            Kind::Field(_) | Kind::TextArea
        ) {
            continue;
        }
        let wanted = host.ui.is_read_only(child.index);
        if (GetWindowLongPtrW(child.hwnd, GWL_STYLE) as u32 & ES_READONLY != 0) != wanted {
            SendMessageW(child.hwnd, EM_SETREADONLY, usize::from(wanted), 0);
            InvalidateRect(child.hwnd, null(), 1);
        }
    }
}

/// Alt+Down opens a closed list, as on a Windows combo box, and Home and End
/// reach the ends of an open one.
fn mapped(message: u32, key: u16, alt: bool, others: bool) -> Option<SelectKey> {
    match (message, key) {
        _ if others => None,
        (WM_SYSKEYDOWN, VK_DOWN) if alt => Some(SelectKey::Open),
        (WM_KEYDOWN, VK_HOME) if !alt => Some(SelectKey::First),
        (WM_KEYDOWN, VK_END) if !alt => Some(SelectKey::Last),
        _ => None,
    }
}

pub(super) unsafe fn select_key(hwnd: HWND, msg: &MSG) -> bool {
    if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return false;
    }
    let down = |key: u16| GetKeyState(i32::from(key)) < 0;
    // Bit 29 of a key message is the Alt key.
    let alt = msg.lParam & (1 << 29) != 0 || down(VK_MENU);
    let others = down(VK_SHIFT) || down(VK_CONTROL);
    let Some(key) = mapped(msg.message, msg.wParam as u16, alt, others) else {
        return false;
    };
    let focus = GetFocus();
    let step = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let from = host.children.iter().find(|child| child.hwnd == focus)?;
        let step = host.ui.select_key(key, from.index)?;
        let (SelectStep::Press(at) | SelectStep::Focus(at)) = step;
        let to = host.children.iter().find(|child| child.index == at)?;
        Some((step, to.hwnd))
    });
    match step {
        Some((SelectStep::Press(_), child)) => queue_action(hwnd, child),
        Some((SelectStep::Focus(_), child)) => {
            SetFocus(child);
            HOST.with_borrow(|host| {
                if let Some(host) = host {
                    host.invalidate_choices(hwnd);
                }
            });
        }
        None => return false,
    }
    true
}

pub(super) unsafe fn minimize(hwnd: HWND) {
    if IsWindowVisible(hwnd) != 0 && crate::frame::popup().is_none() {
        ShowWindow(hwnd, SW_MINIMIZE);
    }
}

/// Annotate the window, and remove the annotation with it: a handle can be used
/// again.
pub(super) unsafe fn dialog_role(hwnd: HWND) {
    let Some(names) = services() else { return };
    let win = ComWindow(hwnd);
    let client = OBJID_CLIENT as u32;
    let role = VARIANT::from(ROLE_SYSTEM_DIALOG as i32);
    let _ = names.SetHwndProp(win, client, 0, PROPID_ACC_ROLE, &role);
    let _ = names.SetHwndProp(win, client, 0, IsDialog_Property_GUID, &VARIANT::from(true));
    editing::SetWindowSubclass(hwnd, destroyed, 4, 0);
}

unsafe fn services() -> Option<IAccPropServices> {
    CoCreateInstance(&CLSID_AccPropServices, None, CLSCTX_INPROC_SERVER).ok()
}

unsafe extern "system" fn destroyed(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        if let Some(names) = services() {
            let properties = [PROPID_ACC_ROLE, IsDialog_Property_GUID];
            let _ = names.ClearHwndProps(ComWindow(hwnd), OBJID_CLIENT as u32, 0, &properties);
        }
        editing::RemoveWindowSubclass(hwnd, destroyed, id);
    }
    editing::DefSubclassProc(hwnd, message, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, UIA_IsDialogPropertyId};

    static LOCKED: AtomicBool = AtomicBool::new(true);

    struct Model;
    impl Application for Model {
        fn initially_visible(&self) -> bool {
            false
        }
        fn dialog_window(&self) -> bool {
            true
        }
        fn title(&self) -> &str {
            "Screen gaps"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            "text"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let locked = LOCKED.load(Ordering::Relaxed);
            ui.field([0, 0, 180, 32], "Name", "name", false)
                .read_only(locked);
            ui.field([0, 40, 180, 32], "Secret", "secret", true)
                .read_only(locked);
            if locked {
                ui.read_only(|ui| ui.text_area([0, 80, 180, 80], "Notes", "notes"));
            } else {
                ui.text_area([0, 80, 180, 80], "Notes", "notes");
            }
            ui
        }
    }

    #[test]
    fn read_only_text_and_the_dialog_role_reach_windows() {
        with_window(Model, false, |hwnd| unsafe {
            let read_only = || {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let children = &slot.as_ref().unwrap().children;
                    children
                        .iter()
                        .map(|child| {
                            GetWindowLongPtrW(child.hwnd, GWL_STYLE) as u32 & ES_READONLY != 0
                        })
                        .collect::<Vec<_>>()
                })
            };
            assert_eq!(read_only(), [true, true, true]);
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let window = automation
                .ElementFromHandle(windows::Win32::Foundation::HWND(hwnd))
                .unwrap();
            let dialog = window
                .GetCurrentPropertyValue(UIA_IsDialogPropertyId)
                .unwrap();
            assert!(bool::try_from(&dialog).unwrap());
            LOCKED.store(false, Ordering::Relaxed);
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            assert_eq!(read_only(), [false, false, false]);
        });
        assert_eq!(
            mapped(WM_SYSKEYDOWN, VK_DOWN, true, false),
            Some(SelectKey::Open)
        );
        assert_eq!(mapped(WM_KEYDOWN, VK_DOWN, false, false), None);
    }
}
