//! Decides what the native backends apply: which surface descriptions changed
//! and which live regions speak. Attributes are set by each backend.
use crate::{surface, windows_state::Field};
use onbit_core::{LiveRegion, Ui};
use std::cell::RefCell;

#[derive(Default)]
pub(crate) struct Tracker {
    regions: Vec<LiveRegion>,
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct Live {
    pub(crate) region: LiveRegion,
    /// The text is new for this key.
    pub(crate) speak: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Default)]
pub(crate) struct Regions {
    pub(crate) current: Vec<Live>,
    pub(crate) removed: Vec<String>,
}

impl Tracker {
    pub(crate) fn update(&mut self, next: &[LiveRegion]) -> Regions {
        let mut regions = Regions::default();
        for region in next {
            if regions.current.iter().any(|l| l.region.key == region.key) {
                continue;
            }
            let mut region = region.clone();
            // Native strings end at NUL.
            region.text = region.text.replace('\0', " ").trim().to_owned();
            let same = |old: &LiveRegion| old.key == region.key && old.text == region.text;
            let speak = !region.text.is_empty() && !self.regions.iter().any(same);
            regions.current.push(Live { region, speak });
        }
        let gone = |old: &&LiveRegion| regions.current.iter().all(|l| l.region.key != old.key);
        regions.removed = self
            .regions
            .iter()
            .filter(gone)
            .map(|old| old.key.clone())
            .collect();
        self.regions = regions.current.iter().map(|l| l.region.clone()).collect();
        regions
    }
}

const TRACKER: Field<RefCell<Tracker>> = Field::new(|state| &state.announced);

/// What to apply to the current window after a render.
pub(crate) fn plan(ui: &Ui) -> (Vec<surface::Described>, Regions) {
    let regions = TRACKER.with(|tracker| tracker.borrow_mut().update(&ui.live_regions));
    (surface::describe(ui), regions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::Politeness;

    fn region(key: &str, text: &str) -> LiveRegion {
        LiveRegion {
            key: key.into(),
            text: text.into(),
            politeness: Politeness::Polite,
        }
    }

    #[test]
    fn a_region_speaks_only_new_text() {
        let mut tracker = Tracker::default();
        let spoken = |tracker: &mut Tracker, next: &[LiveRegion]| -> Vec<String> {
            let regions = tracker.update(next);
            regions
                .current
                .into_iter()
                .filter(|live| live.speak)
                .map(|live| live.region.text)
                .collect()
        };
        assert_eq!(spoken(&mut tracker, &[region("a", "Saved")]), ["Saved"]);
        assert!(spoken(&mut tracker, &[region("a", "Saved")]).is_empty());
        // Another urgency is not another text.
        let mut urgent = region("a", " Saved ");
        urgent.politeness = Politeness::Assertive;
        assert!(spoken(&mut tracker, &[urgent]).is_empty());
        let both = [region("a", "Failed"), region("b", "Failed")];
        assert_eq!(spoken(&mut tracker, &both), ["Failed", "Failed"]);
        assert!(spoken(&mut tracker, &[region("a", "")]).is_empty());
        assert_eq!(spoken(&mut tracker, &[region("a", "Failed")]), ["Failed"]);
        assert_eq!(tracker.update(&[]).removed, ["a"]);
        assert_eq!(spoken(&mut tracker, &[region("a", "Failed")]), ["Failed"]);
    }
}
