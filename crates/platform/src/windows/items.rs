//! Vector icons, item opacity and indeterminate progress bars.
use super::*;

const RUNNING: windows_sys::core::PCWSTR = windows_sys::core::w!("OnbitMarquee");

pub(super) unsafe fn vector_icon(dc: HDC, rect: RECT, icon: VectorIcon, rgb: u32) {
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if let Some(raster) = crate::vector::raster(icon, width, height, rgb) {
        images::draw(dc, rect, &raster);
    }
}

/// Blend what `draw` paints inside `rect` over what `dc` already shows there.
/// The copy that it draws on keeps GDI text, shapes and images unchanged.
pub(super) unsafe fn blended(dc: HDC, rect: RECT, opacity: f64, draw: impl FnOnce(HDC)) {
    if opacity >= 1. {
        return draw(dc);
    }
    let alpha = (opacity.max(0.) * 255.).round() as u8;
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if alpha == 0 || width <= 0 || height <= 0 {
        return;
    }
    let memory = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, width, height);
    if !memory.is_null() && !bitmap.is_null() {
        let previous = SelectObject(memory, bitmap);
        // The same coordinates as `dc`.
        SetViewportOrgEx(memory, -rect.left, -rect.top, null_mut());
        BitBlt(
            memory, rect.left, rect.top, width, height, dc, rect.left, rect.top, SRCCOPY,
        );
        SetBkMode(memory, TRANSPARENT as i32);
        draw(memory);
        AlphaBlend(
            dc,
            rect.left,
            rect.top,
            width,
            height,
            memory,
            rect.left,
            rect.top,
            width,
            height,
            BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: 0,
            },
        );
        SelectObject(memory, previous);
    }
    if !bitmap.is_null() {
        DeleteObject(bitmap);
    }
    if !memory.is_null() {
        DeleteDC(memory);
    }
}

/// Controls that Windows paints itself become layered child windows. Windows
/// accepts that only when the executable manifest declares Windows 8 or later;
/// otherwise the control stays opaque. Owner-drawn controls are blended while
/// painting, and native surfaces belong to the application.
pub(super) unsafe fn fade_control(hwnd: HWND, kind: &Kind, opacity: f64) {
    if !matches!(
        kind,
        Kind::Field(_)
            | Kind::TextArea
            | Kind::Tree(_)
            | Kind::Calendar(_)
            | Kind::Progress(_)
            | Kind::IndeterminateProgress
    ) {
        return;
    }
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    let layered = style | WS_EX_LAYERED as isize;
    if opacity >= 1. {
        if style == layered {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !(WS_EX_LAYERED as isize));
            InvalidateRect(hwnd, null(), 1);
        }
        return;
    }
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, layered);
    let alpha = (opacity.max(0.) * 255.).round() as u8;
    if SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA) == 0 {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
    }
}

/// Whether the opacity of a button or of anything drawn inside it changed.
pub(super) fn refaded(old: &Ui, before: usize, ui: &Ui, index: usize) -> bool {
    let drawn = |ui: &Ui, i: usize| {
        (i..=i + overlays(ui, i).len())
            .map(|j| ui.item_opacity(j))
            .collect::<Vec<_>>()
    };
    (!old.opacities.is_empty() || !ui.opacities.is_empty())
        && drawn(old, before) != drawn(ui, index)
}

/// Start or stop the marquee of one progress control. The control's own timer
/// runs only between the two.
pub(super) unsafe fn marquee(hwnd: HWND, run: bool) {
    if run == !GetPropW(hwnd, RUNNING).is_null() {
        return;
    }
    SendMessageW(hwnd, PBM_SETMARQUEE, usize::from(run), 30);
    if run {
        SetPropW(hwnd, RUNNING, std::ptr::without_provenance_mut(1));
    } else {
        RemovePropW(hwnd, RUNNING);
    }
}

/// Marquees run in a shown window unless motion is reduced.
pub(super) unsafe fn animate_progress(host: &Host, hwnd: HWND) {
    let mut run = None;
    for child in &host.children {
        if host.ui.items[child.index].kind == Kind::IndeterminateProgress {
            let run = *run.get_or_insert_with(|| window_shown(hwnd) && !frames::reduced_motion());
            marquee(child.hwnd, run);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Model;
    impl Application for Model {
        fn title(&self) -> &str {
            "Test"
        }
        fn size(&self) -> (i32, i32) {
            (240, 80)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.opacity(0.5, |ui| ui.indeterminate_progress([0, 40, 200, 16]));
            ui
        }
    }

    #[test]
    fn a_hidden_window_runs_no_marquee() {
        with_window(Model, false, |_| unsafe {
            HOST.with(|slot| {
                let host = slot.borrow();
                let child = &host.as_ref().unwrap().children[0];
                assert!(GetPropW(child.hwnd, RUNNING).is_null());
            });
        });
    }

    #[test]
    fn blending_mixes_with_what_is_already_painted() {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, 4, 4);
            let previous = SelectObject(dc, bitmap);
            let rect = RECT {
                left: 1,
                top: 1,
                right: 3,
                bottom: 3,
            };
            let all = RECT {
                left: 0,
                top: 0,
                right: 4,
                bottom: 4,
            };
            FillRect(dc, &all, GetStockObject(WHITE_BRUSH) as _);
            blended(dc, rect, 0.5, |dc| {
                FillRect(dc, &all, GetStockObject(BLACK_BRUSH) as _);
            });
            let gray = GetPixel(dc, 1, 1) & 0xff;
            assert!((126..=129).contains(&gray), "{gray}");
            assert_eq!(GetPixel(dc, 0, 0), 0x00ff_ffff);
            blended(dc, rect, 0., |_| panic!("nothing to draw"));
            SelectObject(dc, previous);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}

/// The items that lie on a segment: those after it that answer to nothing and
/// fit inside it, in the same scroll area.
pub(super) fn on_segment(ui: &Ui, index: usize) -> Vec<usize> {
    let [x, y, w, h] = ui.items[index].rect;
    let area = ui.scroll_of(index);
    (index + 1..=index + overlays(ui, index).len())
        .filter(|&j| {
            let [a, b, c, d] = ui.items[j].rect;
            ui.scroll_of(j) == area && a >= x && b >= y && a + c <= x + w && b + d <= y + h
        })
        .collect()
}

#[cfg(test)]
mod segment_tests {
    use super::*;
    use onbit_core::{Action, Look, SegmentLook, Style};

    #[test]
    fn a_segment_carries_what_lies_on_it_and_takes_its_name() {
        let mut ui = Ui::default();
        let look = SegmentLook {
            option: Look::new(),
            chosen: Look::new(),
        };
        ui.segments(look, |ui| {
            ui.radio_group([0, 0, 92, 54], &[("a", "")], "tab", "a")
        });
        ui.label_action("tab:a", "General");
        ui.centered_text([0, 32, 86, 16], "General", Style::Body);
        ui.text([0, 80, 86, 16], "below the segment", Style::Body);
        ui.button(
            [0, 100, 80, 30],
            "next",
            Action::from("next"),
            Button::Normal,
        );
        let radio = (0..ui.items.len())
            .find(|&i| matches!(ui.items[i].kind, Kind::Radio { .. }))
            .unwrap();
        ui.items[radio].rect = [0, 0, 86, 54];
        let on = on_segment(&ui, radio);
        assert_eq!(on.len(), 1);
        assert_eq!(ui.items[on[0]].text, "General");
        assert_eq!(control_label(&ui, radio), "General");
    }
}
