//! One common-controls tooltip per window. A native control is a tool of its
//! own, and a drawn item is a rectangle in the window that paints it.
use super::*;
use windows::Win32::UI::Accessibility::PROPID_ACC_HELP;
use windows_sys::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTDT_INITIAL, TTDT_RESHOW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW,
    TTM_DELTOOLW, TTM_SETDELAYTIME, TTM_SETMAXTIPWIDTH, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
};

#[derive(Default)]
pub(super) struct Tips {
    window: HWND,
    tools: Vec<Tool>,
}

#[derive(Clone, PartialEq)]
struct Tool {
    /// The window that receives the pointer.
    owner: HWND,
    /// A control, or a number for a rectangle of `owner`.
    control: Option<(HWND, isize)>,
    id: usize,
    rect: [i32; 4],
    text: String,
    /// Help for assistive technology, unless it repeats the name.
    help: bool,
}

impl Tool {
    fn info(&self, text: *mut u16) -> TTTOOLINFOW {
        let [left, top, right, bottom] = self.rect;
        TTTOOLINFOW {
            // Without the last member, which version 5 does not know.
            cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
            uFlags: match self.control {
                Some(_) => TTF_IDISHWND | TTF_SUBCLASS,
                None => TTF_SUBCLASS,
            },
            hwnd: self.owner,
            uId: self
                .control
                .map_or(self.id, |(control, _)| control as usize),
            rect: RECT {
                left,
                top,
                right,
                bottom,
            },
            lpszText: text,
            ..Default::default()
        }
    }
}

unsafe fn desired(host: &Host, hwnd: HWND) -> Vec<Tool> {
    let ui = &host.ui;
    let mut tools = Vec::new();
    if ui.tooltips.is_empty() {
        return tools;
    }
    let mut owned = Vec::new();
    for child in &host.children {
        let index = child.index;
        // The pointer passes through a surface to the window.
        if matches!(ui.items[index].kind, Kind::NativeSurface(_)) {
            continue;
        }
        owned.push(index);
        // A tool that is taken away closes its open tooltip.
        if let Some(text) = ui.control_tooltip(index).filter(|_| !ui.is_covered(index)) {
            tools.push(Tool {
                owner: hwnd,
                control: Some((child.hwnd, GetWindowLongPtrW(child.hwnd, GWLP_USERDATA))),
                id: 0,
                rect: [0; 4],
                text: text.to_owned(),
                help: text != control_label(ui, index),
            });
        }
    }
    for (&index, text) in &ui.tooltips {
        if owned.contains(&index) || ui.is_covered(index) {
            continue;
        }
        let Some([x, y, w, h]) = ui.visible_rect(index) else {
            continue;
        };
        let (owner, [left, top]) = ui.scroll_of(index).map_or((hwnd, [0, 0]), |area| {
            let [a, b, ..] = ui.scrolls[area].rect;
            (host.areas[area].hwnd, [host.px(a), host.px(b)])
        });
        tools.push(Tool {
            owner,
            control: None,
            id: index + 1,
            rect: [
                host.px(x) - left,
                host.px(y) - top,
                host.px(x + w) - left,
                host.px(y + h) - top,
            ],
            text: text.clone(),
            help: false,
        });
    }
    tools
}

/// Bring the tools in line with the mounted view and its scroll positions.
pub(super) unsafe fn sync(host: &mut Host, hwnd: HWND) {
    let next = desired(host, hwnd);
    if next == host.tips.tools {
        return;
    }
    if host.tips.window.is_null() {
        let window = CreateWindowExW(
            WS_EX_TOPMOST,
            TOOLTIPS_CLASSW,
            null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            hwnd,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        for delay in [TTDT_INITIAL, TTDT_RESHOW] {
            SendMessageW(
                window,
                TTM_SETDELAYTIME,
                delay as usize,
                crate::TOOLTIP_DELAY_MS as isize,
            );
        }
        // Long text wraps.
        SendMessageW(window, TTM_SETMAXTIPWIDTH, 0, host.px(320) as isize);
        host.tips.window = window;
    }
    let window = host.tips.window;
    let previous = std::mem::take(&mut host.tips.tools);
    for tool in previous.iter().filter(|tool| !next.contains(tool)) {
        let info = tool.info(null_mut());
        SendMessageW(window, TTM_DELTOOLW, 0, (&raw const info) as isize);
        if let (Some((control, _)), true, Some(names)) = (tool.control, tool.help, &host.names)
            && IsWindow(control) != 0
        {
            let _ = names.ClearHwndProps(
                ComWindow(control),
                OBJID_CLIENT as u32,
                0,
                &[PROPID_ACC_HELP],
            );
        }
    }
    for tool in next.iter().filter(|tool| !previous.contains(tool)) {
        let mut text = wide(&tool.text);
        let info = tool.info(text.as_mut_ptr());
        SendMessageW(window, TTM_ADDTOOLW, 0, (&raw const info) as isize);
        if let (Some((control, _)), true, Some(names)) = (tool.control, tool.help, &host.names) {
            let _ = names.SetHwndPropStr(
                ComWindow(control),
                OBJID_CLIENT as u32,
                0,
                PROPID_ACC_HELP,
                PCWSTR(text.as_ptr()),
            );
        }
    }
    host.tips.tools = next;
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Controls::{TTM_GETTEXTW, TTM_GETTOOLCOUNT};

    struct Model;
    impl Application for Model {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Tooltips"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.tooltip("Add a file", |ui| {
                let add = Action::none().id("add");
                ui.button([0, 0, 40, 30], "+", add, Button::Normal);
            });
            ui.tooltip("Sum of all rows", |ui| {
                ui.text([0, 40, 100, 20], "Total", Style::Body);
            });
            ui
        }
    }

    #[test]
    fn controls_and_drawn_items_are_tools() {
        with_window(Model, false, |hwnd| unsafe {
            HOST.with(|slot| {
                let mut slot = slot.borrow_mut();
                let host = slot.as_mut().unwrap();
                let window = host.tips.window;
                assert_eq!(SendMessageW(window, TTM_GETTOOLCOUNT, 0, 0), 2);
                for tool in &host.tips.tools {
                    let mut text = [0_u16; 80];
                    let info = tool.info(text.as_mut_ptr());
                    SendMessageW(window, TTM_GETTEXTW, 80, (&raw const info) as isize);
                    let length = text.iter().position(|&c| c == 0).unwrap();
                    assert_eq!(String::from_utf16_lossy(&text[..length]), tool.text);
                }
                host.ui.tooltips.clear();
                sync(host, hwnd);
                assert_eq!(SendMessageW(window, TTM_GETTOOLCOUNT, 0, 0), 0);
            });
        });
    }
}
