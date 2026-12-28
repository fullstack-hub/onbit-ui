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
    GetKeyState, VK_CONTROL, VK_DOWN, VK_END, VK_HOME, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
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
            // Cues stay hidden after a click, and the key stops here. A button paints
            // itself while it takes the focus, so the cue has to be on before that.
            SendMessageW(
                hwnd,
                WM_CHANGEUISTATE,
                UIS_CLEAR as usize | ((UISF_HIDEFOCUS as usize) << 16),
                0,
            );
            SetFocus(child);
            InvalidateRect(child, null(), 0);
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

/// Route editing shortcuts through the same command as the Edit menu before
/// a translated control character can apply the operation a second time.
pub(super) unsafe fn edit_key(msg: &MSG) -> bool {
    use crate::menu::Role;
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let down = |key: u16| GetKeyState(i32::from(key)) < 0;
    let role = match (msg.wParam, down(VK_SHIFT)) {
        (0x41, false) => Role::SelectAll,
        (0x5a, false) => Role::Undo,
        (0x59, false) | (0x5a, true) => Role::Redo,
        _ => return false,
    };
    // AltGr reports Control and Alt and types a character.
    if !down(VK_CONTROL) || down(VK_MENU) || down(VK_LWIN) || down(VK_RWIN) {
        return false;
    }
    let focus = GetFocus();
    if focus.is_null() || focus != msg.hwnd || has_composition(focus) {
        return false;
    }
    let editing = HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        slot.as_ref().is_some_and(|host| {
            host.children.iter().any(|child| {
                child.hwnd == focus
                    && matches!(
                        host.ui.items[child.index].kind,
                        Kind::Field(_) | Kind::TextArea
                    )
            })
        })
    });
    if editing {
        menu::system(focus, role);
    }
    editing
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
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};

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

    struct Picker;
    impl Application for Picker {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Picker"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.select([0, 0, 180, 32], "A", true, "p", &[("a", "A"), ("b", "B")]);
            ui
        }
    }

    #[test]
    fn a_key_into_a_list_opened_with_the_pointer_shows_the_focus() {
        with_window(Picker, false, |hwnd| unsafe {
            let child = |key: &str| {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let host = slot.as_ref().unwrap();
                    let child = host
                        .children
                        .iter()
                        .find(|child| host.ui.items[child.index].action == key);
                    child.unwrap().hwnd
                })
            };
            SetFocus(child("p:toggle"));
            let hide = UIS_SET as usize | ((UISF_HIDEFOCUS as usize) << 16);
            SendMessageW(hwnd, WM_CHANGEUISTATE, hide, 0);
            let msg = MSG {
                hwnd: child("p:toggle"),
                message: WM_KEYDOWN,
                wParam: VK_END as usize,
                ..Default::default()
            };
            assert!(select_key(hwnd, &msg));
            assert_eq!(GetFocus(), child("p:pick:b"));
            let state = SendMessageW(child("p:pick:b"), WM_QUERYUISTATE, 0, 0);
            assert_eq!(state & UISF_HIDEFOCUS as isize, 0);
        });
    }

    struct Toggles;
    impl Application for Toggles {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Toggles"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.switch([0, 0, 40, 28], "One", Action::toggle("one"), false);
            ui.switch([0, 40, 40, 28], "Two", Action::toggle("two"), false);
            ui
        }
    }

    /// The system draws a dotted cue on a button the moment it gets the focus.
    #[test]
    fn a_switch_is_drawn_again_when_it_takes_or_loses_the_focus() {
        with_window(Toggles, false, |root| unsafe {
            let switches: Vec<HWND> = HOST.with(|slot| {
                let slot = slot.borrow();
                let children = &slot.as_ref().unwrap().children;
                children.iter().map(|child| child.hwnd).collect()
            });
            ShowWindow(root, SW_SHOWNOACTIVATE);
            let settle = || {
                for &hwnd in &switches {
                    ValidateRect(hwnd, null());
                }
            };
            let waits = |hwnd| GetUpdateRect(hwnd, null_mut(), 0) != 0;
            settle();
            SetFocus(switches[0]);
            assert!(waits(switches[0]));
            settle();
            SetFocus(switches[1]);
            assert!(waits(switches[0]) && waits(switches[1]));
        });
    }

    struct TextField {
        locked: bool,
    }
    impl Application for TextField {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Text field"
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
            ui.field([0, 0, 180, 32], "Name", "name", false)
                .read_only(self.locked);
            ui
        }
    }

    #[test]
    fn control_a_selects_read_only_text() {
        select_text(true);
    }

    #[test]
    fn control_a_selects_editable_text() {
        select_text(false);
    }

    #[test]
    fn redo_shortcuts_and_menu_only_reapply_an_undone_edit() {
        use crate::menu::Role;
        with_window(TextField { locked: false }, false, |root| unsafe {
            let field = HOST.with(|slot| slot.borrow().as_ref().unwrap().children[0].hwnd);
            SetFocus(field);
            let text = || typing::committed(field, false);
            let key = |letter: u8, shift: bool| {
                let mut original = [0; 256];
                GetKeyboardState(original.as_mut_ptr());
                let mut keys = [0; 256];
                keys[usize::from(VK_CONTROL)] = 0x80;
                if shift {
                    keys[usize::from(VK_SHIFT)] = 0x80;
                }
                SetKeyboardState(keys.as_ptr());
                process_message(&MSG {
                    hwnd: field,
                    message: WM_KEYDOWN,
                    wParam: usize::from(letter),
                    ..Default::default()
                });
                SetKeyboardState(original.as_ptr());
            };
            let replace = |letter: u8| {
                menu::system(root, Role::SelectAll);
                SendMessageW(field, WM_CHAR, usize::from(letter), 0);
            };
            replace(b'b');
            key(b'Y', false);
            assert_eq!(text(), "b");
            key(b'Z', false);
            assert_eq!(text(), "text");
            menu::system(root, Role::Redo);
            assert_eq!(text(), "b");
            key(b'Y', false);
            assert_eq!(text(), "b");
            menu::system(root, Role::Undo);
            assert_eq!(text(), "text");
            key(b'Y', false);
            assert_eq!(text(), "b");
            key(b'Z', false);
            key(b'Z', true);
            assert_eq!(text(), "b");
            key(b'Z', false);
            replace(b'c');
            menu::system(root, Role::Redo);
            assert_eq!(text(), "c");
        });
    }

    fn select_text(locked: bool) {
        const EM_GETSEL: u32 = 0x00b0;
        const EM_SETSEL: u32 = 0x00b1;
        with_window(TextField { locked }, false, |_| unsafe {
            let field = HOST.with(|slot| slot.borrow().as_ref().unwrap().children[0].hwnd);
            SetFocus(field);
            SendMessageW(field, EM_SETSEL, 4, 4);
            let initial = SendMessageW(field, EM_GETSEL, 0, 0);
            assert_eq!((initial & 0xffff, initial >> 16), (4, 4));
            let mut keys = [0u8; 256];
            GetKeyboardState(keys.as_mut_ptr());
            let before = keys;
            keys[usize::from(VK_CONTROL)] = 0x80;
            SetKeyboardState(keys.as_ptr());
            let msg = MSG {
                hwnd: field,
                message: WM_KEYDOWN,
                wParam: usize::from(b'A'),
                ..Default::default()
            };
            for modifier in [VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN] {
                let mut chord = keys;
                chord[usize::from(modifier)] = 0x80;
                SetKeyboardState(chord.as_ptr());
                let taken = edit_key(&msg);
                SetKeyboardState(keys.as_ptr());
                assert!(!taken);
                assert_eq!(SendMessageW(field, EM_GETSEL, 0, 0), initial);
            }
            // Selection must already be available on key down, even if the
            // input method never generates a control character.
            process_message(&msg);
            let immediate = SendMessageW(field, EM_GETSEL, 0, 0);
            let mut next = MSG::default();
            while PeekMessageW(&mut next, null_mut(), 0, 0, PM_REMOVE) != 0 {
                process_message(&next);
            }
            SetKeyboardState(before.as_ptr());
            assert_eq!((immediate & 0xffff, immediate >> 16), (0, 4));
            let selection = SendMessageW(field, EM_GETSEL, 0, 0);
            assert_eq!((selection & 0xffff, selection >> 16), (0, 4));
        });
    }
}
