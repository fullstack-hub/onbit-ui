//! Popup and title bar state shared by the backends.
use onbit_core::{Application, Popup, Style, Theme, TitleBar, TitleBarInsets};
use std::cell::Cell;

/// Per window values, fixed before the native window exists.
#[derive(Default)]
pub(crate) struct Frame {
    #[cfg(any(windows, target_os = "linux", test))]
    title: std::cell::RefCell<String>,
    pub popup: Cell<Option<Popup>>,
    /// The window draws its content in the title bar.
    pub titled: Cell<bool>,
    /// The system title bar takes the color of the window.
    blended: Cell<bool>,
    /// The colors last given to the native title bar.
    #[cfg(any(windows, target_os = "macos", test))]
    applied: Cell<Option<Blend>>,
    /// Height of the title bar as last read from the model.
    pub height: Cell<i32>,
    /// Hit test codes of the drawn caption button under the pointer and held.
    #[cfg(windows)]
    pub hot: Cell<u32>,
    #[cfg(windows)]
    pub pressed: Cell<u32>,
    /// GTK widgets of the content and the header bars holding window buttons.
    #[cfg(target_os = "linux")]
    pub content: Cell<usize>,
    #[cfg(target_os = "linux")]
    pub headers: Cell<[usize; 2]>,
    #[cfg(target_os = "linux")]
    pub fullscreen: Cell<bool>,
    /// A temporary Wayland unmap while restoring this window.
    #[cfg(target_os = "linux")]
    pub remapping: Cell<bool>,
    /// A press in a drag region: window, root position and event time.
    #[cfg(target_os = "linux")]
    pub press: Cell<Option<(usize, [i32; 2], u32)>>,
    insets: Cell<Option<TitleBarInsets>>,
}

pub(crate) const FRAME: crate::windows_state::Field<Frame> =
    crate::windows_state::Field::new(|state| &state.frame);

/// Read the model's choice before the current window is created.
pub(crate) fn open(model: &dyn Application) {
    let popup = model.popup();
    let titled = popup.is_none() && model.title_bar().is_some();
    let blended = popup.is_none() && !titled && model.blended_title_bar().is_some();
    FRAME.with(|frame| {
        #[cfg(any(windows, target_os = "linux", test))]
        model.title().clone_into(&mut frame.title.borrow_mut());
        frame.popup.set(popup);
        frame.titled.set(titled);
        frame.blended.set(blended);
    });
}

#[cfg(any(windows, target_os = "linux", test))]
pub(crate) fn title_changed(next: &str) -> bool {
    FRAME.with(|frame| {
        let mut title = frame.title.borrow_mut();
        if title.as_str() == next {
            return false;
        }
        next.clone_into(&mut title);
        true
    })
}

pub(crate) fn popup() -> Option<Popup> {
    FRAME.with(|frame| frame.popup.get())
}

/// The title bar settings of a window that opted in.
pub(crate) fn title_bar(model: &dyn Application) -> Option<TitleBar> {
    FRAME.with(|frame| frame.titled.get()).then(|| {
        let bar = model.title_bar().unwrap_or(TitleBar::new(0));
        FRAME.with(|frame| frame.height.set(bar.height));
        bar
    })
}

/// The colors of a blended title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Blend {
    pub background: u32,
    /// The title and other marks on the bar. AppKit picks its own.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub ink: u32,
    pub hide_title: bool,
}

/// The title bar colors of a window that opted in, in the theme of its view.
pub(crate) fn blend(model: &dyn Application, theme: Theme) -> Option<Blend> {
    if !FRAME.with(|frame| frame.blended.get()) {
        return None;
    }
    let bar = model.blended_title_bar()?;
    Some(Blend {
        background: theme.fill(bar.fill),
        ink: theme.ink(Style::Body),
        hide_title: bar.hide_title,
    })
}

/// The colors to give to the native title bar, when they are new.
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn blend_change(model: &dyn Application, theme: Theme) -> Option<Blend> {
    let next = blend(model, theme)?;
    FRAME.with(|frame| (frame.applied.replace(Some(next)) != Some(next)).then_some(next))
}

/// Tell the model about new insets. True when a render should follow.
pub(crate) fn insets(model: &mut dyn Application, next: TitleBarInsets) -> bool {
    let changed = FRAME.with(|frame| frame.insets.replace(Some(next)) != Some(next));
    if changed {
        model.title_bar_insets_changed(next);
    }
    changed
}

/// Screen bounds of an anchored popup, kept inside the work area that holds its
/// top left corner. A popup larger than the work area keeps that corner.
pub(crate) fn anchored([x, y]: [i32; 2], [w, h]: [i32; 2], work_areas: &[[i32; 4]]) -> [i32; 4] {
    let area = work_areas.iter().find(|[a, b, c, d]| {
        x >= *a && y >= *b && x < a.saturating_add(*c) && y < b.saturating_add(*d)
    });
    let Some(&[a, b, c, d]) = area.or(work_areas.first()) else {
        return [x, y, w, h];
    };
    let fit = |at: i32, length: i32, start: i32, space: i32| {
        if length > space {
            at
        } else {
            at.clamp(start, start + space - length)
        }
    };
    [fit(x, w, a, c), fit(y, h, b, d), w, h]
}

/// Buttons drawn over an extended title bar where the system has none of its own.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Caption {
    Minimize,
    Maximize,
    Close,
}

#[cfg(any(windows, test))]
pub(crate) const CAPTION_WIDTH: i32 = 46;

/// Rectangles of the buttons at the top right of a window of this width.
#[cfg(any(windows, test))]
pub(crate) fn caption_buttons(
    width: i32,
    height: i32,
    minimize: bool,
    maximize: bool,
) -> Vec<(Caption, [i32; 4])> {
    let height = height.clamp(30, 48);
    let shown: Vec<_> = [
        (Caption::Minimize, minimize),
        (Caption::Maximize, maximize),
        (Caption::Close, true),
    ]
    .into_iter()
    .filter_map(|(kind, shown)| shown.then_some(kind))
    .collect();
    let left = width - shown.len() as i32 * CAPTION_WIDTH;
    shown
        .into_iter()
        .enumerate()
        .map(|(i, kind)| {
            let x = left + i as i32 * CAPTION_WIDTH;
            (kind, [x, 0, CAPTION_WIDTH, height])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchored_popups_stay_on_their_display() {
        let areas = [[0, 25, 1440, 875], [-1920, 0, 1920, 1080]];
        assert_eq!(
            anchored([100, 100], [200, 100], &areas),
            [100, 100, 200, 100]
        );
        assert_eq!(
            anchored([1400, 880], [200, 100], &areas),
            [1240, 800, 200, 100]
        );
        assert_eq!(
            anchored([-30, 10], [200, 100], &areas),
            [-200, 10, 200, 100]
        );
        assert_eq!(anchored([10, 30], [2000, 100], &areas), [10, 30, 2000, 100]);
        assert_eq!(anchored([10, 30], [20, 10], &[]), [10, 30, 20, 10]);
    }

    #[test]
    fn caption_buttons_end_at_the_right_edge() {
        let all = caption_buttons(800, 44, true, true);
        assert_eq!(all[0], (Caption::Minimize, [662, 0, 46, 44]));
        assert_eq!(all[2], (Caption::Close, [754, 0, 46, 44]));
        let close = caption_buttons(800, 20, false, false);
        assert_eq!(close, [(Caption::Close, [754, 0, 46, 30])]);
    }
}

#[cfg(test)]
mod blend_tests {
    use super::*;
    use onbit_core::{Action, BlendedTitleBar, Fill, Ui};

    #[derive(Default)]
    struct Model {
        fill: Option<Fill>,
        titled: bool,
    }
    impl Application for Model {
        fn title(&self) -> &str {
            "Blend"
        }
        fn size(&self) -> (i32, i32) {
            (1, 1)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            Ui::default()
        }
        fn title_bar(&self) -> Option<TitleBar> {
            self.titled.then(|| TitleBar::new(40))
        }
        fn blended_title_bar(&self) -> Option<BlendedTitleBar> {
            self.fill.map(BlendedTitleBar::new)
        }
    }

    /// The state of a window belongs to the current window of this thread.
    fn window() {
        crate::backend::WINDOWS.with(|windows| windows.insert());
    }

    #[test]
    fn native_window_title_updates_only_when_changed() {
        window();
        let model = Model {
            fill: None,
            titled: false,
        };
        open(&model);
        assert!(!title_changed(model.title()));
        assert!(title_changed("연결됨"));
        assert!(!title_changed("연결됨"));
        assert!(title_changed(""));
    }

    #[test]
    fn a_blended_title_bar_follows_the_theme() {
        let model = Model {
            fill: Some(Fill::Canvas),
            titled: false,
        };
        window();
        open(&model);
        for theme in [Theme::Light, Theme::Dark] {
            let next = blend_change(&model, theme).expect("new colors");
            assert_eq!(next.background, theme.fill(Fill::Canvas));
            assert_eq!(next.ink, theme.ink(Style::Body));
            assert_eq!(blend_change(&model, theme), None);
        }
    }

    #[test]
    fn only_a_window_that_opted_in_is_blended() {
        let mut model = Model::default();
        window();
        open(&model);
        model.fill = Some(Fill::Canvas);
        assert_eq!(blend(&model, Theme::Light), None);
        model.titled = true;
        open(&model);
        assert_eq!(blend(&model, Theme::Light), None);
    }
}
