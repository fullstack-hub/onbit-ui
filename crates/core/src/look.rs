//! Colors and corners that an application chooses for native controls, stored
//! beside the items. The backends hand them to the system's own drawing hooks,
//! so input, focus and accessibility stay those of the native control.
use crate::{
    Button, Fill, Kind, PickerLook, Style, Theme, Ui,
    layout::{ButtonBuilder, Control, Layout},
};

/// The colors of one state. A color that is not set follows the usual state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shade {
    pub fill: Option<Fill>,
    pub border: Option<Fill>,
    /// The color of the label. Its font counts only in [`Look::rest`].
    pub ink: Option<Style>,
}

impl Shade {
    pub const fn new() -> Self {
        Self {
            fill: None,
            border: None,
            ink: None,
        }
    }
    pub const fn fill(mut self, fill: Fill) -> Self {
        self.fill = Some(fill);
        self
    }
    pub const fn border(mut self, border: Fill) -> Self {
        self.border = Some(border);
        self
    }
    pub const fn ink(mut self, ink: Style) -> Self {
        self.ink = Some(ink);
        self
    }
}

/// How a native control looks. Anything that is not set keeps the usual
/// appearance of the control. Semantic colors follow the theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub rest: Shade,
    /// Under the pointer. A button with a fill of its own gets a slightly
    /// stronger one when this has none.
    pub hovered: Shade,
    /// While the button is held down. Derived like `hovered` when not set.
    pub pressed: Shade,
    /// With the keyboard focus. A border here replaces the system's focus ring.
    pub focused: Shade,
    pub radius: Option<i32>,
    /// Space before and after the text of a field or a left-aligned button.
    pub padding: Option<[i32; 2]>,
    /// The placeholder of a field.
    pub hint: Option<Style>,
    /// The filled track of a slider or the fill of a switch, check box or
    /// radio button that is on. The second color sets the mark or knob.
    /// macOS draws a check box that is off with the
    /// fill and border of `rest` when both are set; the other systems have an
    /// outlined box of their own.
    pub accent: Option<(Fill, Fill)>,
}

impl Look {
    pub const fn new() -> Self {
        const NONE: Shade = Shade::new();
        Self {
            rest: NONE,
            hovered: NONE,
            pressed: NONE,
            focused: NONE,
            radius: None,
            padding: None,
            hint: None,
            accent: None,
        }
    }
    pub const fn fill(mut self, fill: Fill) -> Self {
        self.rest.fill = Some(fill);
        self
    }
    pub const fn border(mut self, border: Fill) -> Self {
        self.rest.border = Some(border);
        self
    }
    /// The color and the font of the label.
    pub const fn ink(mut self, ink: Style) -> Self {
        self.rest.ink = Some(ink);
        self
    }
    pub const fn hovered(mut self, shade: Shade) -> Self {
        self.hovered = shade;
        self
    }
    pub const fn pressed(mut self, shade: Shade) -> Self {
        self.pressed = shade;
        self
    }
    pub const fn focused(mut self, shade: Shade) -> Self {
        self.focused = shade;
        self
    }
    pub const fn radius(mut self, radius: i32) -> Self {
        self.radius = Some(radius);
        self
    }
    pub const fn padding(mut self, before: i32, after: i32) -> Self {
        self.padding = Some([before, after]);
        self
    }
    pub const fn hint(mut self, hint: Style) -> Self {
        self.hint = Some(hint);
        self
    }
    pub const fn accent(mut self, fill: Fill, mark: Fill) -> Self {
        self.accent = Some((fill, mark));
        self
    }
}

/// A soft shadow around a box, such as an open list or a card that floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: u32,
    /// From 0 to 1.
    pub opacity: f64,
    /// Distance over which the shadow fades out.
    pub blur: i32,
    /// To the right and down.
    pub offset: [i32; 2],
}

impl Default for Shadow {
    /// The shadow of a menu.
    fn default() -> Self {
        Self {
            color: 0,
            opacity: 0.28,
            blur: 24,
            offset: [0, 8],
        }
    }
}

/// The states of a control that its colors depend on.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
}

/// A look with the colors of the theme and of the control filled in.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Painted {
    /// Usual, hovered, pressed and focused.
    fills: [Option<u32>; 4],
    borders: [Option<u32>; 4],
    inks: [Option<u32>; 4],
    pub radius: i32,
    pub padding: [i32; 2],
    pub hint: u32,
    /// The font of the label.
    pub font: Style,
    /// The focused border takes the place of the system's ring.
    pub own_ring: bool,
}

/// What to draw for one state.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub fill: Option<u32>,
    /// Color and width.
    pub border: Option<(u32, i32)>,
    pub ink: u32,
}

impl Painted {
    pub fn at(&self, held: Held) -> Paint {
        let [rest, hovered, pressed, focused] = [0, 1, 2, 3];
        let pick = |list: &[Option<u32>; 4], order: [(bool, usize); 3]| {
            order
                .into_iter()
                .find_map(|(on, state)| list[state].filter(|_| on))
                .or(list[rest])
        };
        let order = [
            (held.pressed, pressed),
            (held.hovered, hovered),
            (held.focused, focused),
        ];
        let ring = self.borders[focused].filter(|_| held.focused);
        let border = pick(&self.borders, order).map(|color| (color, 1));
        Paint {
            fill: pick(&self.fills, order),
            border: ring.map(|color| (color, 2)).or(border),
            ink: pick(&self.inks, order).unwrap_or(0),
        }
    }

    /// Whether the pointer changes anything.
    pub fn hovers(&self) -> bool {
        [self.fills, self.borders, self.inks]
            .iter()
            .any(|list| list[1].is_some_and(|color| Some(color) != list[0]))
    }
}

/// `front` over `back`, covering this many percent.
fn over(front: u32, percent: u32, back: u32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let part = |color: u32| (color >> shift) & 255;
        out | ((part(front) * percent + part(back) * (100 - percent) + 50) / 100) << shift
    })
}

/// The looks of radio buttons that are drawn as segments, [`Ui::segments`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SegmentLook {
    pub option: Look,
    /// The segment that is on. Without a fill it takes the selection color.
    pub chosen: Look,
}

impl Look {
    fn painted(&self, kind: &Kind, theme: Theme) -> Painted {
        let button = match kind {
            Kind::Btn(style) => Some(*style),
            _ => None,
        };
        // The usual colors of the control, for what the look leaves open.
        let (fill, border, ink) = match button {
            None => (
                Some(theme.fill(Fill::Card)),
                Some(theme.fill(Fill::Outline)),
                theme.ink(Style::Body),
            ),
            Some(style) => match theme.button_colors(style) {
                Some((fill, ink)) => (Some(fill), None, ink),
                None if style == Button::Normal => (
                    Some(theme.fill(Fill::SurfaceContainer)),
                    None,
                    theme.ink(Style::Body),
                ),
                None => (None, None, theme.ink(Style::Body)),
            },
        };
        let shades = [self.rest, self.hovered, self.pressed, self.focused];
        let mut fills = shades.map(|shade| shade.fill.map(|fill| theme.fill(fill)));
        let mut borders = shades.map(|shade| shade.border.map(|border| theme.fill(border)));
        let mut inks = shades.map(|shade| shade.ink.map(|ink| theme.ink(ink)));
        fills[0] = fills[0].or(fill);
        borders[0] = borders[0].or(border);
        inks[0] = inks[0].or(Some(ink));
        if button.is_some() {
            // A button always answers the pointer when it has a surface.
            for (state, percent) in [(1, 6), (2, 12)] {
                let base = if state == 2 { fills[1] } else { None };
                let base = base.filter(|_| shades[1].fill.is_some()).or(fills[0]);
                let derived = base.map(|base| {
                    let percent = if shades[1].fill.is_some() { 6 } else { percent };
                    over(inks[0].unwrap_or(0), percent, base)
                });
                fills[state] = fills[state].or(derived);
            }
        }
        let row = matches!(button, Some(Button::Row | Button::ActiveRow));
        Painted {
            fills,
            borders,
            inks,
            radius: self.radius.unwrap_or(7).max(0),
            padding: self.padding.unwrap_or(match button {
                Some(_) if row => [9, 9],
                Some(_) => [0, 0],
                None => [8, 8],
            }),
            hint: theme.ink(self.hint.unwrap_or(Style::Muted)),
            font: self.rest.ink.unwrap_or(Style::Body),
            own_ring: self.focused.border.is_some(),
        }
    }
}

impl Ui {
    /// Draw the buttons, fields, text areas, sliders, switches, check boxes and
    /// radio buttons that `content` adds with these colors and corners. They stay
    /// native controls. The system draws a new state by itself, without a
    /// render of the view. An inner call replaces an outer one.
    pub fn look(&mut self, look: Look, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        for index in start..self.items.len() {
            self.dress(index, look);
        }
    }

    /// Draw the radio buttons that `content` adds as segments: the whole area
    /// of each one takes a look and the round mark is not drawn. They stay
    /// radio buttons of the system, with its keys and its accessibility.
    pub fn segments(&mut self, look: SegmentLook, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        let end = self.items.len();
        self.segment(start..end, look);
    }

    fn segment(&mut self, range: std::ops::Range<usize>, look: SegmentLook) {
        for index in range {
            let Kind::Radio { on, .. } = self.items[index].kind else {
                continue;
            };
            let mut shape = if on { look.chosen } else { look.option };
            if on {
                shape.rest.fill = shape.rest.fill.or(Some(Fill::Selected));
            }
            shape.padding = shape.padding.or(Some([8, 8]));
            self.segments.insert(index);
            self.looks.insert(index, shape);
        }
    }

    /// Whether a radio button is drawn as a segment.
    #[doc(hidden)]
    pub fn is_segment(&self, index: usize) -> bool {
        self.segments.contains(&index)
    }

    pub(crate) fn dress(&mut self, index: usize, look: Look) {
        if self.items.get(index).is_some_and(|item| {
            matches!(
                item.kind,
                Kind::Btn(_)
                    | Kind::Field(_)
                    | Kind::TextArea
                    | Kind::Check(_)
                    | Kind::Radio { .. }
                    | Kind::Switch(_)
                    | Kind::Range(_)
            )
        }) {
            self.looks.entry(index).or_insert(look);
        }
    }

    /// The colors of a button, field or text area with a look.
    #[doc(hidden)]
    pub fn painted(&self, index: usize) -> Option<Painted> {
        let look = self.looks.get(&index)?;
        let kind = &self.items.get(index)?.kind;
        // A segment answers the pointer like a button.
        let kind = match kind {
            Kind::Radio { .. } if self.is_segment(index) => &Kind::Btn(Button::Normal),
            Kind::Btn(_) | Kind::Field(_) | Kind::TextArea => kind,
            _ => return None,
        };
        Some(look.painted(kind, self.theme))
    }

    /// The accent colors of a slider, switch, check box or radio button.
    #[doc(hidden)]
    pub fn look_accent(&self, index: usize) -> Option<(u32, u32)> {
        let (fill, mark) = self.looks.get(&index)?.accent?;
        Some((self.theme.fill(fill), self.theme.fill(mark)))
    }

    /// The fill and the outline of a check box that is off, when its look has
    /// both.
    #[doc(hidden)]
    pub fn look_box(&self, index: usize) -> Option<(u32, u32)> {
        let rest = self.looks.get(&index)?.rest;
        let (fill, border) = (rest.fill?, rest.border?);
        matches!(self.items.get(index)?.kind, Kind::Check(_))
            .then(|| (self.theme.fill(fill), self.theme.fill(border)))
    }

    /// Cast this shadow from the boxes that `content` adds.
    pub fn shadow(&mut self, shadow: Shadow, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        for index in start..self.items.len() {
            if matches!(self.items[index].kind, Kind::Box(..)) {
                self.shadows.entry(index).or_insert(shadow);
            }
        }
    }

    /// Tell assistive technology whether the buttons that `content` adds are
    /// the chosen ones of their group. Nothing changes on screen.
    /// [`Button::Selected`] and [`Button::ActiveRow`] are selected already.
    pub fn selected(&mut self, selected: bool, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        for index in start..self.items.len() {
            if matches!(self.items[index].kind, Kind::Btn(_)) {
                self.selections.entry(index).or_insert(selected);
            }
        }
    }

    #[doc(hidden)]
    pub fn is_selected(&self, index: usize) -> bool {
        self.selections.get(&index).copied().unwrap_or_else(|| {
            self.items.get(index).is_some_and(|item| {
                matches!(item.kind, Kind::Btn(Button::Selected | Button::ActiveRow))
            })
        })
    }

    /// Show the check boxes that `content` adds as partly on while `mixed` is
    /// set, with the system's own mixed state. It covers the checked value
    /// until the application renders without it. A click still runs the
    /// action of the box.
    pub fn mixed(&mut self, mixed: bool, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        for index in start..self.items.len() {
            self.set_mixed(index, mixed);
        }
    }

    pub(crate) fn set_mixed(&mut self, index: usize, mixed: bool) {
        if mixed && matches!(self.items[index].kind, Kind::Check(_)) {
            self.mixed.insert(index);
        }
    }

    /// Whether a check box is partly on.
    #[doc(hidden)]
    pub fn is_mixed(&self, index: usize) -> bool {
        self.mixed.contains(&index)
    }

    /// Show `text` in the text areas that `content` adds while they are empty.
    pub fn placeholder(&mut self, text: impl Into<String>, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        let text = text.into();
        for index in start..self.items.len() {
            if matches!(self.items[index].kind, Kind::TextArea) && !text.is_empty() {
                self.placeholders
                    .entry(index)
                    .or_insert_with(|| text.clone());
            }
        }
    }

    /// Items with a look that changes under the pointer at a window point. A
    /// button keeps the state while the pointer is over something that lies on
    /// it, such as a smaller button, and loses it under anything else.
    #[doc(hidden)]
    pub fn hovered(&self, x: i32, y: i32) -> Vec<usize> {
        let candidates = self.looks.keys().copied().filter(|&index| {
            self.item_contains(index, x, y)
                && self.is_enabled(index)
                && self.painted(index).is_some_and(|look| look.hovers())
        });
        candidates
            .filter(|&index| {
                let area = self.visible_rect(index);
                (index + 1..self.items.len()).all(|above| {
                    matches!(self.items[above].kind, Kind::Text(_) | Kind::Icon(..))
                        || !self.item_contains(above, x, y)
                        || self.lies_on(above, index)
                        || self
                            .visible_rect(above)
                            .zip(area)
                            .is_some_and(|(above, below)| within(above, below))
                })
            })
            .collect()
    }

    /// Whether an item was added later than another one, inside its rectangle.
    #[doc(hidden)]
    pub fn lies_on(&self, above: usize, below: usize) -> bool {
        above > below
            && self.scroll_of(above) == self.scroll_of(below)
            && within(self.items[above].rect, self.items[below].rect)
    }
}

fn within([a, b, c, d]: [i32; 4], [x, y, w, h]: [i32; 4]) -> bool {
    a >= x && b >= y && a + c <= x + w && b + d <= y + h
}

impl Layout<'_> {
    /// As [`Ui::look`], for flow controls.
    pub fn look(&mut self, look: Look, content: impl FnOnce(&mut Self)) {
        let start = self.ui.items.len();
        content(self);
        for index in start..self.ui.items.len() {
            self.ui.dress(index, look);
        }
    }

    /// As [`Ui::segments`], for flow controls.
    pub fn segments(&mut self, look: SegmentLook, content: impl FnOnce(&mut Self)) {
        let start = self.ui.items.len();
        content(self);
        let end = self.ui.items.len();
        self.ui.segment(start..end, look);
    }

    /// As [`Ui::picker_look`], for flow controls.
    pub fn picker_look(&mut self, look: PickerLook, content: impl FnOnce(&mut Self)) {
        let outer = self.ui.picker.replace(look);
        content(self);
        self.ui.picker = outer;
    }
}

impl Control<'_> {
    /// The colors and corners of this control, as [`Ui::look`].
    pub fn look(self, look: Look) -> Self {
        if let Some(index) = self.index {
            self.ui.dress(index, look);
        }
        self
    }
}

impl ButtonBuilder<'_, '_> {
    /// The colors and corners of the button, as [`Ui::look`].
    pub fn look(mut self, look: Look) -> Self {
        self.look = Some(look);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;

    const CARD: [i32; 4] = [0, 0, 200, 100];
    fn hover() -> Look {
        Look::new()
            .fill(Fill::Rgb(0x101010))
            .ink(Style::Color(0xffffff))
            .hovered(Shade::new().fill(Fill::Rgb(0x202020)))
            .focused(Shade::new().border(Fill::Rgb(0x00ff00)))
    }
    fn button(ui: &mut Ui, rect: [i32; 4], id: &str) {
        ui.button(rect, id, Action::none().id(id), Button::Plain);
    }

    #[test]
    fn states_override_in_order_and_open_values_follow_the_control() {
        let mut ui = Ui::default();
        ui.look(hover(), |ui| button(ui, CARD, "a"));
        ui.look(Look::new().radius(12), |ui| {
            ui.button(CARD, "b", Action::none(), Button::Primary);
            ui.field(CARD, "", "f", false);
            ui.text(CARD, "text", Style::Body);
        });
        let look = ui.painted(0).unwrap();
        let state = |hovered, pressed, focused| {
            look.at(Held {
                hovered,
                pressed,
                focused,
            })
        };
        assert_eq!(state(false, false, false).fill, Some(0x101010));
        assert_eq!(state(false, false, false).border, None);
        assert_eq!(state(true, false, false).fill, Some(0x202020));
        // Not set, so it goes a step further than the hovered fill.
        assert_eq!(state(true, true, false).fill, Some(0x2d2d2d));
        let focused = state(true, false, true);
        assert_eq!(
            (focused.fill, focused.border),
            (Some(0x202020), Some((0xff00, 2)))
        );
        assert!(look.own_ring);
        let primary = ui.painted(1).unwrap();
        let (fill, ink) = Theme::Light.pair(Fill::Blue);
        let rest = primary.at(Held::default());
        assert_eq!((rest.fill, rest.ink, primary.radius), (Some(fill), ink, 12));
        assert!(primary.hovers() && !primary.own_ring);
        // A field has a border and does not answer the pointer by itself.
        let field = ui.painted(2).unwrap();
        assert!(field.at(Held::default()).border.is_some() && !field.hovers());
        assert_eq!(ui.painted(3), None);
    }

    #[test]
    fn a_card_stays_hovered_over_its_own_buttons_and_not_under_a_list() {
        let mut ui = Ui::default();
        ui.look(hover(), |ui| {
            button(ui, CARD, "card");
            button(ui, [150, 10, 40, 30], "inner");
        });
        ui.text([0, 0, 300, 20], "Label", Style::Body);
        assert_eq!(ui.hovered(20, 50), [0]);
        assert_eq!(ui.hovered(160, 20), [0, 1]);
        assert_eq!(ui.hovered(250, 20), [0; 0]);
        ui.panel([0, 40, 200, 200], Fill::Card, 8);
        assert_eq!(ui.hovered(20, 50), [0; 0]);
        assert_eq!(ui.hovered(20, 30), [0]);
        ui.disabled.insert(0);
        assert_eq!(ui.hovered(20, 30), [0; 0]);
    }

    #[test]
    fn inner_calls_win_and_only_fitting_items_take_a_value() {
        let mut ui = Ui::default();
        ui.look(hover(), |ui| {
            ui.look(Look::new().radius(3), |ui| button(ui, CARD, "a"));
        });
        assert_eq!(ui.looks[&0].radius, Some(3));
        ui.placeholder("Notes", |ui| {
            ui.text_area(CARD, "Notes", "n");
            ui.field(CARD, "Name", "f", false);
        });
        assert_eq!(ui.placeholders.len(), 1);
        ui.shadow(Shadow::default(), |ui| {
            ui.panel(CARD, Fill::Card, 8);
            ui.text(CARD, "", Style::Body);
        });
        assert_eq!(ui.shadows.len(), 1);
        ui.button(CARD, "Tab", Action::none(), Button::Selected);
        ui.selected(true, |ui| button(ui, CARD, "b"));
        ui.selected(false, |ui| {
            ui.button(CARD, "c", Action::none(), Button::Selected)
        });
        let last = ui.items.len();
        assert_eq!(
            [last - 3, last - 2, last - 1].map(|i| ui.is_selected(i)),
            [true, true, false]
        );
    }

    #[test]
    fn semantic_colors_follow_the_theme() {
        let mut ui = Ui::default();
        ui.look(
            Look::new().fill(Fill::Card).accent(Fill::Green, Fill::Card),
            |ui| {
                button(ui, CARD, "a");
                ui.check(CARD, "Check", Action::none(), true);
            },
        );
        ui.apply_theme(Theme::Dark);
        let fill = ui.painted(0).unwrap().at(Held::default()).fill;
        assert_eq!(fill, Some(Theme::Dark.fill(Fill::Card)));
        assert_eq!([ui.look_box(0), ui.look_box(1)], [None; 2]);
        ui.looks
            .insert(1, Look::new().fill(Fill::Card).border(Fill::Line));
        let colors = (Theme::Dark.fill(Fill::Card), Theme::Dark.fill(Fill::Line));
        assert_eq!(ui.look_box(1), Some(colors));
        ui.looks
            .insert(1, Look::new().accent(Fill::Green, Fill::Card));
        assert_eq!(
            ui.look_accent(1),
            Some((Theme::Dark.fill(Fill::Green), Theme::Dark.fill(Fill::Card)))
        );
    }
}
