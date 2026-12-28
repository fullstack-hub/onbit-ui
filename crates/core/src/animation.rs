//! Frames of an application animation at the display's refresh rate.
use std::time::Duration;

/// The time of one frame, passed to `Application::animation_frame`.
///
/// Position an animation from the times here, not from the number of calls,
/// so that dropped frames do not slow it down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationFrame {
    /// Time since the first frame of this run. It is zero for that frame and
    /// keeps counting while the window is hidden.
    pub elapsed: Duration,
    /// Time since the previous frame, zero for the first one. After the window
    /// was hidden this is the whole gap.
    pub delta: Duration,
    /// The system asks for reduced motion. Show the final state and return
    /// false from `Application::wants_animation_frames`.
    pub reduced_motion: bool,
}

impl AnimationFrame {
    /// Progress from 0 to 1 through a `duration` that started with `elapsed`
    /// at zero. It is 1 under reduced motion.
    pub fn progress(&self, duration: Duration) -> f64 {
        if self.reduced_motion || self.elapsed >= duration {
            1.0
        } else {
            self.elapsed.as_secs_f64() / duration.as_secs_f64()
        }
    }
}

#[cfg(test)]
#[test]
fn progress_follows_time_and_ends_at_once_under_reduced_motion() {
    let second = Duration::from_secs(1);
    let mut frame = AnimationFrame {
        elapsed: Duration::from_millis(250),
        delta: Duration::ZERO,
        reduced_motion: false,
    };
    assert_eq!(frame.progress(second), 0.25);
    assert_eq!(frame.progress(Duration::ZERO), 1.0);
    frame.elapsed = second * 3;
    assert_eq!(frame.progress(second), 1.0);
    frame.elapsed = Duration::ZERO;
    frame.reduced_motion = true;
    assert_eq!(frame.progress(second), 1.0);
}
