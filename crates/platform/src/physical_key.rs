// IBM PC Set 1 physical positions are also used to normalize hardware keys
// from the other backends. The high byte identifies the extended positions.
pub fn pc(code: u16) -> &'static str {
    match code {
        0x01 => "Escape",
        0x02..=0x0b => [
            "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8",
            "Digit9", "Digit0",
        ][usize::from(code - 0x02)],
        0x0c => "Minus",
        0x0d => "Equal",
        0x0e => "Backspace",
        0x0f => "Tab",
        0x10..=0x19 => [
            "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP",
        ][usize::from(code - 0x10)],
        0x1a => "BracketLeft",
        0x1b => "BracketRight",
        0x1c => "Enter",
        0x1d => "ControlLeft",
        0x1e..=0x26 => [
            "KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL",
        ][usize::from(code - 0x1e)],
        0x27 => "Semicolon",
        0x28 => "Quote",
        0x29 => "Backquote",
        0x2a => "ShiftLeft",
        0x2b => "Backslash",
        0x2c..=0x32 => {
            ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM"][usize::from(code - 0x2c)]
        }
        0x33 => "Comma",
        0x34 => "Period",
        0x35 => "Slash",
        0x36 => "ShiftRight",
        0x37 => "NumpadMultiply",
        0x38 => "AltLeft",
        0x39 => "Space",
        0x3a => "CapsLock",
        0x3b..=0x44 => {
            ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"][usize::from(code - 0x3b)]
        }
        0x45 => "NumLock",
        0x46 => "ScrollLock",
        0x47..=0x53 => [
            "Numpad7",
            "Numpad8",
            "Numpad9",
            "NumpadSubtract",
            "Numpad4",
            "Numpad5",
            "Numpad6",
            "NumpadAdd",
            "Numpad1",
            "Numpad2",
            "Numpad3",
            "Numpad0",
            "NumpadDecimal",
        ][usize::from(code - 0x47)],
        0x56 => "IntlBackslash",
        0x57 => "F11",
        0x58 => "F12",
        0x64..=0x6e => [
            "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23",
        ][usize::from(code - 0x64)],
        0x76 => "F24",
        0x70 => "KanaMode",
        0x73 => "IntlRo",
        0x79 => "Convert",
        0x7b => "NonConvert",
        0x7d => "IntlYen",
        0x11c => "NumpadEnter",
        0x11d => "ControlRight",
        0x135 => "NumpadDivide",
        0x137 => "PrintScreen",
        0x138 => "AltRight",
        0x145 => "Pause",
        0x147 => "Home",
        0x148 => "ArrowUp",
        0x149 => "PageUp",
        0x14b => "ArrowLeft",
        0x14d => "ArrowRight",
        0x14f => "End",
        0x150 => "ArrowDown",
        0x151 => "PageDown",
        0x152 => "Insert",
        0x153 => "Delete",
        0x15b => "MetaLeft",
        0x15c => "MetaRight",
        0x15d => "ContextMenu",
        _ => "Unidentified",
    }
}

#[cfg(any(windows, target_os = "linux", test))]
pub fn observes_focused_button(
    app: &dyn onbit_core::Application,
    kind: &onbit_core::Kind,
    code: &'static str,
) -> bool {
    use onbit_core::Kind;

    matches!(
        kind,
        Kind::Btn(_) | Kind::Radio { .. } | Kind::Check(_) | Kind::Switch(_)
    ) && app.observes_focused_button_keys()
        && !app.keeps_button_key_native(code)
}

#[cfg(any(target_os = "windows", test))]
pub fn windows(virtual_key: usize, scan: u16) -> &'static str {
    match virtual_key {
        0x15 => "Lang1", // VK_HANGUL
        0x19 => "Lang2", // VK_HANJA
        0x13 => "Pause",
        0x2c => "PrintScreen",
        0xad => "AudioVolumeMute",
        0xae => "AudioVolumeDown",
        0xaf => "AudioVolumeUp",
        _ => pc(scan),
    }
}

#[cfg(target_os = "linux")]
pub fn evdev(code: u16) -> &'static str {
    match code {
        96 => pc(0x11c),
        97 => pc(0x11d),
        98 => pc(0x135),
        99 => pc(0x137),
        100 => pc(0x138),
        102 => pc(0x147),
        103 => pc(0x148),
        104 => pc(0x149),
        105 => pc(0x14b),
        106 => pc(0x14d),
        107 => pc(0x14f),
        108 => pc(0x150),
        109 => pc(0x151),
        110 => pc(0x152),
        111 => pc(0x153),
        119 => pc(0x145),
        122 => "Lang1",
        123 => "Lang2",
        125 => pc(0x15b),
        126 => pc(0x15c),
        127 | 139 => pc(0x15d),
        183..=193 => pc(code - 183 + 0x64),
        194 => pc(0x76),
        89 => "IntlRo",
        90 => "KanaMode",
        92 => "Convert",
        94 => "NonConvert",
        124 => "IntlYen",
        117 => "NumpadEqual",
        121 => "NumpadComma",
        113 => "AudioVolumeMute",
        114 => "AudioVolumeDown",
        115 => "AudioVolumeUp",
        1..=88 => pc(code),
        _ => "Unidentified",
    }
}

#[cfg(target_os = "macos")]
pub fn appkit(code: u16) -> &'static str {
    // ANSI, ISO and JIS positions through kVK_Function.
    const SCANS: [u16; 64] = [
        0x1e, 0x1f, 0x20, 0x21, 0x23, 0x22, 0x2c, 0x2d, 0x2e, 0x2f, 0x56, 0x30, 0x10, 0x11, 0x12,
        0x13, 0x15, 0x14, 0x02, 0x03, 0x04, 0x05, 0x07, 0x06, 0x0d, 0x0a, 0x08, 0x0c, 0x09, 0x0b,
        0x1b, 0x18, 0x16, 0x1a, 0x17, 0x19, 0x1c, 0x26, 0x24, 0x28, 0x25, 0x27, 0x2b, 0x33, 0x35,
        0x31, 0x32, 0x34, 0x0f, 0x39, 0x29, 0x0e, 0, 0x01, 0x15c, 0x15b, 0x2a, 0x3a, 0x38, 0x1d,
        0x36, 0x138, 0x11d, 0,
    ];
    match code {
        0x00..=0x3e => pc(SCANS[usize::from(code)]),
        0x3f => "Fn",
        0x40 => "F17",
        0x41 => "NumpadDecimal",
        0x43 => "NumpadMultiply",
        0x45 => "NumpadAdd",
        0x47 => "NumLock",
        0x48 => "AudioVolumeUp",
        0x49 => "AudioVolumeDown",
        0x4a => "AudioVolumeMute",
        0x4b => "NumpadDivide",
        0x4c => "NumpadEnter",
        0x4e => "NumpadSubtract",
        0x4f => "F18",
        0x50 => "F19",
        0x51 => "NumpadEqual",
        0x52..=0x59 => [
            "Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7",
        ][usize::from(code - 0x52)],
        0x5a => "F20",
        0x5b => "Numpad8",
        0x5c => "Numpad9",
        0x5d => "IntlYen",
        0x5e => "IntlRo",
        0x5f => "NumpadComma",
        0x60 => "F5",
        0x61 => "F6",
        0x62 => "F7",
        0x63 => "F3",
        0x64 => "F8",
        0x65 => "F9",
        0x66 => "Lang2",
        0x67 => "F11",
        0x68 => "Lang1",
        0x69 => "F13",
        0x6a => "F16",
        0x6b => "F14",
        0x6d => "F10",
        0x6e => "ContextMenu",
        0x6f => "F12",
        0x71 => "F15",
        0x72 => "Help",
        0x73 => "Home",
        0x74 => "PageUp",
        0x75 => "Delete",
        0x76 => "F4",
        0x77 => "End",
        0x78 => "F2",
        0x79 => "PageDown",
        0x7a => "F1",
        0x7b => "ArrowLeft",
        0x7c => "ArrowRight",
        0x7d => "ArrowDown",
        0x7e => "ArrowUp",
        _ => "Unidentified",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Application, Button, Kind, Ui};

    struct Model {
        capturing: bool,
    }

    impl Application for Model {
        fn observes_focused_button_keys(&self) -> bool {
            self.capturing
        }

        fn keeps_button_key_native(&self, code: &'static str) -> bool {
            matches!(code, "Enter" | "NumpadEnter" | "Backspace")
        }

        fn title(&self) -> &str {
            ""
        }

        fn size(&self) -> (i32, i32) {
            (0, 0)
        }

        fn render(&self) -> Ui {
            Ui::default()
        }

        fn value(&self, _: &str) -> &str {
            ""
        }

        fn edit(&mut self, _: &str, _: String) {}

        fn dispatch(&mut self, _: &Action) {}
    }

    #[test]
    fn focused_keys_only_extend_to_buttons_during_capture() {
        let mut model = Model { capturing: false };
        let button = Kind::Btn(Button::Normal);
        assert!(!observes_focused_button(&model, &button, "F11"));

        model.capturing = true;
        for kind in [&button, &Kind::Check(false), &Kind::Switch(false)] {
            for code in ["F11", "Escape", "KeyA"] {
                assert!(observes_focused_button(&model, kind, code));
            }
            for code in ["Enter", "NumpadEnter", "Backspace"] {
                assert!(!observes_focused_button(&model, kind, code));
            }
        }
        for kind in [
            Kind::Field(false),
            Kind::Field(true),
            Kind::TextArea,
            Kind::Progress(0.0),
        ] {
            assert!(!observes_focused_button(&model, &kind, "F11"));
        }
    }

    #[test]
    fn pc_positions_match_browser_codes() {
        for (scan, code) in [
            (0x1e, "KeyA"),
            (0x10, "KeyQ"),
            (0x1d, "ControlLeft"),
            (0x11d, "ControlRight"),
            (0x1c, "Enter"),
            (0x11c, "NumpadEnter"),
            (0x50, "Numpad2"),
            (0x150, "ArrowDown"),
            (0x7d, "IntlYen"),
        ] {
            assert_eq!(pc(scan), code);
        }
    }

    #[test]
    fn windows_language_keys_override_scan_codes() {
        assert_eq!(windows(0x15, 0x138), "Lang1");
        assert_eq!(windows(0x19, 0x11d), "Lang2");
        assert_eq!(windows(0x41, 0x1e), "KeyA");
        assert_eq!(windows(0x7c, 0x64), "F13");
        assert_eq!(windows(0x87, 0x76), "F24");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn appkit_uses_the_same_physical_codes() {
        assert_eq!(appkit(0x66), "Lang2");
        assert_eq!(appkit(0x68), "Lang1");
        for (native, scan) in [
            (0, 0x1e),
            (12, 0x10),
            (59, 0x1d),
            (62, 0x11d),
            (36, 0x1c),
            (76, 0x11c),
            (84, 0x50),
            (125, 0x150),
            (93, 0x7d),
        ] {
            assert_eq!(appkit(native), pc(scan), "keycode {native}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn evdev_uses_the_same_physical_codes() {
        assert_eq!(evdev(122), "Lang1");
        assert_eq!(evdev(123), "Lang2");
        assert_eq!(evdev(183), "F13");
        assert_eq!(evdev(194), "F24");
        for (native, scan) in [
            (30, 0x1e),
            (16, 0x10),
            (29, 0x1d),
            (97, 0x11d),
            (28, 0x1c),
            (96, 0x11c),
            (80, 0x50),
            (108, 0x150),
            (124, 0x7d),
        ] {
            assert_eq!(evdev(native), pc(scan), "keycode {native}");
        }
    }
}
