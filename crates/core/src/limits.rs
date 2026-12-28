//! What the user can do to the size of a window.

/// Preferred proportions of the resizable part of the window content.
/// See [`Application::window_aspect`](crate::Application::window_aspect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowAspect {
    /// Source dimensions. A zero in either direction disables the constraint.
    pub source: (u32, u32),
    /// Width and height of fixed content (for instance a sidebar and a toolbar)
    /// in logical units. Do not include system borders or a native menu bar.
    pub extra: (i32, i32),
    /// Optional upper bound of the proportional area in logical units,
    /// excluding fixed content. The minimum window size takes precedence.
    pub maximum: Option<(i32, i32)>,
}

impl WindowAspect {
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            source: (width, height),
            extra: (0, 0),
            maximum: None,
        }
    }

    pub fn excluding(mut self, width: i32, height: i32) -> Self {
        self.extra = (width.clamp(0, 65535), height.clamp(0, 65535));
        self
    }

    pub fn max_size(mut self, width: i32, height: i32) -> Self {
        self.maximum = Some((width.clamp(1, 65535), height.clamp(1, 65535)));
        self
    }

    /// Ratio of width to height, if defined.
    pub fn ratio(self) -> Option<f64> {
        let (w, h) = self.source;
        (w != 0 && h != 0).then(|| f64::from(w) / f64::from(h))
    }
}

/// See [`Application::window_limits`](crate::Application::window_limits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowLimits {
    /// Smallest size of the content, in logical units. The title bar is part
    /// of the content only when [`TitleBar`](crate::TitleBar) extends into it,
    /// and a menu bar inside the window is not. `None` keeps the system's.
    pub min_size: Option<(i32, i32)>,
    /// Whether the user can resize and maximize the window.
    pub resizable: bool,
}

impl Default for WindowLimits {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowLimits {
    /// A resizable window without a minimum of its own.
    pub fn new() -> Self {
        Self {
            min_size: None,
            resizable: true,
        }
    }

    pub fn min_size(mut self, width: i32, height: i32) -> Self {
        self.min_size = Some((width.clamp(1, 65535), height.clamp(1, 65535)));
        self
    }

    /// Project a proposed content size onto the aspect, using the horizontal
    /// drag when `from_width` is set. Sizes are in the host's units, with
    /// `scale` host units per logical unit. Round the fixed content first so
    /// a second proposal in the same direction keeps the size unchanged.
    pub fn constrain(
        self,
        aspect: WindowAspect,
        proposed: [i32; 2],
        scale: f64,
        from_width: bool,
    ) -> [i32; 2] {
        let Some(ratio) = aspect.ratio() else {
            return proposed;
        };
        if !self.resizable || !scale.is_finite() || scale <= 0.0 {
            return proposed;
        }
        let px = |v: i32| (f64::from(v.max(0)) * scale).round() as i32;
        let (x, y) = (px(aspect.extra.0), px(aspect.extra.1));
        let (mw, mh) = self.min_size.unwrap_or_default();
        let (min_w, min_h) = ((px(mw) - x).max(1), (px(mh) - y).max(1));
        let width = |h| (f64::from(h) * ratio).round() as i32;
        let height = |w| (f64::from(w) / ratio).round() as i32;
        let (lo_w, lo_h) = (min_w.max(width(min_h)), min_h.max(height(min_w)));
        let (hi_w, hi_h) = aspect.maximum.map_or((i32::MAX, i32::MAX), |(w, h)| {
            let (w, h) = (px(w), px(h));
            (w.min(width(h)).max(lo_w), h.min(height(w)).max(lo_h))
        });
        let (w, h) = if from_width {
            let w = proposed[0].saturating_sub(x).clamp(lo_w, hi_w);
            (w, height(w).clamp(min_h, hi_h))
        } else {
            let h = proposed[1].saturating_sub(y).clamp(lo_h, hi_h);
            (width(h).clamp(min_w, hi_w), h)
        };
        [w.saturating_add(x), h.saturating_add(y)]
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::WindowLimits;

    #[test]
    fn aspect_keeps_tools_outside_the_resized_area() {
        let landscape = super::WindowAspect::new(1920, 1080).excluding(240, 40);
        let portrait = super::WindowAspect::new(1080, 1920).excluding(240, 40);
        let limits = WindowLimits::new().min_size(400, 280);
        assert_eq!(
            limits.constrain(landscape, [1040, 400], 1., true),
            [1040, 490]
        );
        assert_eq!(
            limits.constrain(landscape, [450, 490], 1., false),
            [1040, 490]
        );
        assert_eq!(limits.constrain(portrait, [456, 300], 1., true), [456, 424]);
        assert_eq!(
            limits.constrain(portrait, [420, 424], 1., false),
            [456, 424]
        );
        assert_eq!(
            limits.constrain(landscape, [1560, 417], 1.5, true),
            [1560, 735]
        );
        assert_eq!(
            limits.constrain(landscape, [800, 735], 1.5, false),
            [1560, 735]
        );
        assert_eq!(
            limits.constrain(landscape, [242, 200], 1., true),
            [667, 280]
        );
        assert_eq!(limits.constrain(portrait, [240, 41], 1., false), [400, 324]);
    }

    #[test]
    fn aspect_stabilizes_across_repeated_proposals() {
        let limits = WindowLimits::new().min_size(319, 207);
        for (w, h) in [(16, 9), (4, 3), (9, 16), (1, 1), (1170, 2532)] {
            let aspect = super::WindowAspect::new(w, h).excluding(213, 39);
            for scale in [0.75, 1., 1.25, 1.5, 2.] {
                for width in [false, true] {
                    for edge in 0..1024 {
                        let [x, y] = limits.constrain(aspect, [edge, edge], scale, width);
                        assert!(
                            x >= (319. * scale).round() as i32
                                && y >= (207. * scale).round() as i32
                        );
                        let a = x - (213. * scale).round() as i32;
                        let b = y - (39. * scale).round() as i32;
                        assert!((a * h as i32 - b * w as i32).abs() <= w.max(h) as i32);
                        assert_eq!(limits.constrain(aspect, [x, y], scale, width), [x, y]);
                    }
                }
            }
        }
    }

    #[test]
    fn fixed_controls_do_not_reduce_the_original_size_cap() {
        let limits = WindowLimits::new().min_size(200, 200);
        let aspect = super::WindowAspect::new(1080, 1920)
            .excluding(360, 40)
            .max_size(540, 960);
        for from_width in [true, false] {
            assert_eq!(
                limits.constrain(aspect, [4000, 4000], 1., from_width),
                [900, 1000]
            );
            assert_eq!(
                limits.constrain(aspect, [4000, 4000], 2., from_width),
                [1800, 2000]
            );
            let tiny = super::WindowAspect::new(16, 9).max_size(80, 45);
            assert_eq!(limits.constrain(tiny, [1, 1], 1., from_width), [356, 200]);
        }
    }

    #[test]
    fn aspect_is_optional_for_each_resize() {
        let limits = WindowLimits::new();
        for aspect in [
            super::WindowAspect::new(0, 9),
            super::WindowAspect::new(16, 0),
        ] {
            assert_eq!(limits.constrain(aspect, [100, 200], 1., true), [100, 200]);
        }
        let aspect = super::WindowAspect::new(16, 9).excluding(-3, -1);
        assert_eq!(limits.constrain(aspect, [160, 123], 1., true), [160, 90]);
        assert_eq!(
            limits
                .resizable(false)
                .constrain(aspect, [160, 123], 1., true),
            [160, 123]
        );
    }

    #[test]
    fn sizes_stay_usable() {
        let limits = WindowLimits::new().min_size(0, 100_000).resizable(false);
        assert_eq!(limits.min_size, Some((1, 65535)));
        assert!(!limits.resizable);
        assert!(WindowLimits::default().resizable);
    }
}
