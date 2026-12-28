//! Semantic presentation for Onbit composites. Native editors keep their OS appearance.
use crate::{Fill, Style, Ui};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Variant {
    #[default]
    Default,
    Filled,
    Outline,
    Soft,
}

impl Ui {
    /// Scope a presentation to the controls inside the closure, including nested layouts.
    pub fn variant(&mut self, variant: Variant, render: impl FnOnce(&mut Ui)) {
        let previous = std::mem::replace(&mut self.variant, variant);
        render(self);
        self.variant = previous;
    }

    pub(crate) fn decoration(&mut self, [x, y, w, h]: [i32; 4], radius: i32) {
        match self.variant {
            Variant::Default => (),
            Variant::Soft => self.panel([x, y, w, h], Fill::Selected, radius),
            Variant::Filled => self.panel([x, y, w, h], Fill::Blue, radius),
            Variant::Outline => {
                self.panel([x, y, w, h], Fill::Blue, radius);
                if w > 2 && h > 2 {
                    self.panel(
                        [x + 1, y + 1, w - 2, h - 2],
                        Fill::Card,
                        (radius - 1).max(0),
                    );
                }
            }
        }
    }

    pub(crate) fn foreground(&self, normal: Style) -> Style {
        if self.variant == Variant::Filled {
            Style::OnPrimary
        } else if self.variant == Variant::Soft {
            Style::OnSelected
        } else {
            normal
        }
    }
}
