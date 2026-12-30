//! A new scale keeps the logical rectangles, so an unchanged item would keep
//! the pixels and fonts it was mounted with.
use super::*;

impl Host {
    /// Resize mounted and cached controls in place. Recreating them would lose
    /// text, selection, composition and focus.
    pub(super) unsafe fn rescale(&mut self, hwnd: HWND) {
        self.laid_out = self.scale;
        self.month_sizes.clear();
        // Controls hold their old handle until they receive a new one.
        let stale: Vec<HFONT> = self
            .fonts
            .get_mut()
            .drain(..)
            .map(|(.., font)| font)
            .collect();
        for index in 0..self.areas.len() {
            self.fit_area(index);
        }
        for child in &self.children {
            self.rescale_child(child.hwnd, &self.ui, child.index);
        }
        for scene in &self.cache {
            for child in &scene.children {
                self.rescale_child(child.hwnd, &scene.ui, child.index);
            }
        }
        for font in stale {
            DeleteObject(font);
        }
        // Labels and boxes are drawn by the parent.
        RedrawWindow(
            hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_FRAME,
        );
    }

    unsafe fn rescale_child(&self, child: HWND, ui: &Ui, index: usize) {
        let item = &ui.items[index];
        if surface::name(item).is_some() {
            self.place_surface(child, self.placed(ui, index));
            return;
        }
        if matches!(item.kind, Kind::Calendar(_)) {
            calendar::fit(self, child, self.placed(ui, index));
            return;
        }
        let font = ui.painted(index).map_or(Style::Body, |look| look.font);
        SendMessageW(child, WM_SETFONT, self.font(font) as usize, 0);
        let [x, y, w, h] = self.placed(ui, index);
        SetWindowPos(child, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        match item.kind {
            Kind::Field(_) => editing::refit_single_line(child),
            // Rich Edit takes the color from the new font otherwise.
            Kind::TextArea => editing::multiline_theme(child, ui.theme),
            Kind::Tree(_) => tree::size_rows(self, child),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{
        data::{Tree, TreeNode},
        forms::Date,
    };
    use std::{cell::Cell, rc::Rc};
    use windows_sys::Win32::{
        System::Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources},
        UI::{Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::GetClientRect},
    };

    const EM_GETSEL: u32 = 0x00b0;
    const EM_SETSEL: u32 = 0x00b1;

    struct Model(Rc<Cell<usize>>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Scale"
        }
        fn size(&self) -> (i32, i32) {
            (480, 360)
        }
        fn scene_key(&self) -> Option<&str> {
            Some(["form", "other"][self.0.get()])
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            if self.0.get() == 1 {
                ui.button(
                    [10, 10, 120, 32],
                    "Other",
                    Action::none().id("other"),
                    Button::Normal,
                );
                return ui;
            }
            ui.text([10, 4, 200, 20], "Label", Style::Body);
            ui.button(
                [10, 30, 120, 32],
                "Press",
                Action::none().id("press"),
                Button::Normal,
            );
            ui.field([10, 70, 200, 32], "Name", "name", false);
            ui.text_area([10, 110, 200, 80], "Notes", "notes");
            ui.tree(
                [220, 30, 180, 160],
                "Tree",
                Tree {
                    roots: vec![TreeNode {
                        key: "root".into(),
                        label: "Root".into(),
                        children: vec![],
                    }],
                    expanded: Default::default(),
                },
                Action::none().id("tree"),
            );
            ui.calendar([10, 200, 260, 150], "Day", "day", Date::CALENDAR_MIN);
            ui
        }
    }

    unsafe fn host<T>(f: impl FnOnce(&mut Host) -> T) -> T {
        HOST.with(|slot| f(slot.borrow_mut().as_mut().unwrap()))
    }

    unsafe fn children() -> Vec<(HWND, Item)> {
        host(|h| {
            h.children
                .iter()
                .map(|c| (c.hwnd, h.ui.items[c.index].clone()))
                .collect()
        })
    }

    unsafe fn height_of(font: HFONT) -> i32 {
        let mut info = LOGFONTW::default();
        let size = std::mem::size_of::<LOGFONTW>() as i32;
        assert_ne!(
            GetObjectW(font, size, (&raw mut info).cast()),
            0,
            "dead font"
        );
        info.lfHeight
    }

    unsafe fn check(hwnd: HWND, label: &str) {
        let (scale, body) = host(|h| (h.scale, height_of(h.font(Style::Body))));
        let px = |n: i32| (f64::from(n) * scale).round() as i32;
        assert_eq!(body, -px(14), "{label}: parent label font");
        for (child, item) in children() {
            let mut rect = RECT::default();
            GetWindowRect(child, &mut rect);
            MapWindowPoints(null_mut(), hwnd, (&raw mut rect).cast::<POINT>(), 2);
            let [x, y, w, h] = item.rect.map(px);
            // A month keeps its natural size, centered inside the box.
            if matches!(item.kind, Kind::Calendar(_)) {
                let dx = (rect.left - x) - (x + w - rect.right);
                let dy = (rect.top - y) - (y + h - rect.bottom);
                assert!(
                    dx.abs() <= 1 && dy.abs() <= 1,
                    "{label}: calendar {dx} {dy}"
                );
                assert!(rect.left >= x && rect.top >= y, "{label}: calendar bounds");
                continue;
            }
            assert_eq!(
                [rect.left, rect.top, rect.right, rect.bottom],
                [x, y, x + w, y + h],
                "{label}: {} position",
                item.action
            );
            if !matches!(item.kind, Kind::TextArea) {
                let font = SendMessageW(child, WM_GETFONT, 0, 0) as HFONT;
                assert_eq!(height_of(font), -px(14), "{label}: {} font", item.action);
            }
            if matches!(item.kind, Kind::Field(_)) {
                let dc = GetDC(child);
                let old = SelectObject(dc, SendMessageW(child, WM_GETFONT, 0, 0) as HFONT);
                let mut metrics = TEXTMETRICW::default();
                GetTextMetricsW(dc, &mut metrics);
                SelectObject(dc, old);
                ReleaseDC(child, dc);
                let mut client = RECT::default();
                GetClientRect(child, &mut client);
                assert_eq!(client.bottom, metrics.tmHeight + 2, "{label}: line height");
            }
            if matches!(item.kind, Kind::Tree(_)) {
                // Tree views round item heights down to an even number.
                let row = SendMessageW(child, TVM_GETITEMHEIGHT, 0, 0) as i32;
                assert_eq!(row, px(26) & !1, "{label}: tree row");
            }
        }
    }

    unsafe fn set_scale(hwnd: HWND, scale: f64) {
        host(|h| {
            h.scale = scale;
            h.render(hwnd);
        });
    }

    unsafe fn selection(hwnd: HWND) -> isize {
        SendMessageW(hwnd, EM_GETSEL, 0, 0)
    }

    unsafe fn text(hwnd: HWND) -> String {
        let mut buffer = [0u16; 64];
        let len = GetWindowTextW(hwnd, buffer.as_mut_ptr(), 64);
        String::from_utf16_lossy(&buffer[..len as usize])
    }

    #[test]
    fn a_scale_change_resizes_mounted_and_cached_controls_in_place() {
        let page = Rc::new(Cell::new(0));
        with_window(Model(page.clone()), false, |hwnd| unsafe {
            assert_eq!(IsWindowVisible(hwnd), 0);
            let real = host(|h| h.scale);
            check(hwnd, "mounted");
            let form = children();
            let find = |name: &str| form.iter().find(|(_, i)| i.action == name).unwrap().0;
            let (field, notes) = (find("name"), find("notes"));
            SetWindowTextW(notes, wide("first\r\nsecond").as_ptr());
            SendMessageW(notes, EM_SETSEL, 2, 9);
            SetWindowTextW(field, wide("한글 입력").as_ptr());
            SetFocus(field);
            SendMessageW(field, EM_SETSEL, 1, 3);
            assert_eq!(GetFocus(), field);
            let state = |label: &str| {
                let now: Vec<_> = children().iter().map(|c| c.0).collect();
                assert_eq!(now, form.iter().map(|c| c.0).collect::<Vec<_>>(), "{label}");
                assert_eq!(text(field), "한글 입력", "{label}");
                assert_eq!(selection(field), 1 | 3 << 16, "{label}");
                assert_eq!(selection(notes), 2 | 9 << 16, "{label}");
                assert_eq!(GetFocus(), field, "{label}");
            };

            set_scale(hwnd, real * 2.);
            check(hwnd, "doubled");
            state("doubled");

            // The window message reads the real DPI and returns to it.
            let mut suggested = RECT::default();
            GetWindowRect(hwnd, &mut suggested);
            suggested.right += 40;
            suggested.bottom += 40;
            SendMessageW(hwnd, WM_DPICHANGED, 0, (&raw const suggested) as isize);
            assert_eq!(host(|h| h.scale), real);
            check(hwnd, "message");
            state("message");

            // Controls of a cached scene follow while another one is shown.
            SetFocus(hwnd);
            page.set(1);
            set_scale(hwnd, real);
            set_scale(hwnd, real * 2.);
            check(hwnd, "other scene");
            page.set(0);
            set_scale(hwnd, real * 2.);
            check(hwnd, "restored scene");
            SetFocus(field);
            state("restored scene");

            let objects = || GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
            for _ in 0..4 {
                set_scale(hwnd, real);
                set_scale(hwnd, real * 2.);
            }
            let settled = objects();
            for _ in 0..40 {
                set_scale(hwnd, real);
                set_scale(hwnd, real * 2.);
            }
            assert!(objects() < settled + 20, "{settled} -> {}", objects());
        });
    }

    #[test]
    fn a_scale_change_keeps_multiline_text_size_and_color() {
        let page = Rc::new(Cell::new(0));
        with_window(Model(page), false, |hwnd| unsafe {
            let real = host(|h| h.scale);
            let notes = children()
                .into_iter()
                .find(|(_, i)| i.action == "notes")
                .unwrap()
                .0;
            SetWindowTextW(notes, wide("sample").as_ptr());
            let before = editing::char_format(notes);
            set_scale(hwnd, real * 2.);
            let after = editing::char_format(notes);
            if let (Some((height, color)), Some((new_height, new_color))) = (before, after) {
                assert!(
                    (new_height - 2 * height).abs() <= height / 5,
                    "{height} -> {new_height}"
                );
                assert_eq!(new_color, color);
            } else {
                panic!("rich edit unavailable");
            }
        });
    }
}
