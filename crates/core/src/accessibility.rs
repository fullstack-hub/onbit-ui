//! Accessible descriptions of application-drawn surfaces, and text that screen
//! readers speak when it changes. Neither draws anything or takes input.
use crate::Ui;

/// What a surface is to a screen reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceRole {
    /// A picture.
    Image,
    /// A region with its own content.
    #[default]
    Group,
    /// Text that the application draws. Its current text is the value. There is
    /// no text navigation or editing interface.
    TextArea,
}

/// Set with [`Ui::surface_accessibility`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceAccessibility {
    /// Name of the surface.
    pub surface: String,
    pub role: SurfaceRole,
    pub label: String,
    pub value: String,
}

/// How urgently a screen reader speaks a [`LiveRegion`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Politeness {
    /// After the current speech.
    #[default]
    Polite,
    /// Interrupting the current speech.
    Assertive,
}

/// Set with [`Ui::live_region`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRegion {
    pub key: String,
    pub text: String,
    pub politeness: Politeness,
}

impl Ui {
    /// Name the surface called `surface` for screen readers, with its role and
    /// changing `value`, for example the current line of drawn text. An empty
    /// `value` is not exposed. The last call for a surface counts.
    pub fn surface_accessibility(
        &mut self,
        surface: impl Into<String>,
        role: SurfaceRole,
        label: impl Into<String>,
        value: impl Into<String>,
    ) {
        let next = SurfaceAccessibility {
            surface: surface.into(),
            role,
            label: label.into(),
            value: value.into(),
        };
        self.surface_accessibility
            .retain(|old| old.surface != next.surface);
        self.surface_accessibility.push(next);
    }

    /// Have screen readers speak `text` when it appears under `key` or differs
    /// from the previous view. Rendering the same text again is silent, and so
    /// is empty text. Drop the region, or render it empty once, to say the same
    /// text again. Nothing is drawn: show the text separately. The first region
    /// with a key counts.
    pub fn live_region(
        &mut self,
        key: impl Into<String>,
        text: impl Into<String>,
        politeness: Politeness,
    ) {
        let key = key.into();
        if self.live_regions.iter().all(|region| region.key != key) {
            self.live_regions.push(LiveRegion {
                key,
                text: text.into(),
                politeness,
            });
        }
    }
}

#[test]
fn a_surface_keeps_the_last_description_and_a_region_the_first() {
    let mut ui = Ui::default();
    ui.surface_accessibility("a", SurfaceRole::Image, "First", "");
    ui.surface_accessibility("a", SurfaceRole::TextArea, "Second", "line");
    ui.live_region("status", "Saved", Politeness::Polite);
    ui.live_region("status", "Failed", Politeness::Assertive);
    assert_eq!(ui.surface_accessibility.len(), 1);
    assert_eq!(ui.surface_accessibility[0].label, "Second");
    assert_eq!(ui.live_regions.len(), 1);
    assert_eq!(ui.live_regions[0].text, "Saved");
    assert!(ui.items.is_empty());
}
