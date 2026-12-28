//! 작은 정보를 표시하는 컴포넌트 빌더입니다.
use crate::widgets::Rect;
use crate::{Action, Ui, Variant};

fn sized(mut rect: Rect, size: Option<(i32, i32)>) -> Rect {
    if let Some((w, h)) = size {
        rect[2] = w.max(0).min(rect[2]);
        rect[3] = h.max(0).min(rect[3]);
    }
    rect
}
fn with_variant(ui: &mut Ui, variant: Option<Variant>, render: impl FnOnce(&mut Ui)) {
    let previous = ui.variant;
    if let Some(variant) = variant {
        ui.variant = variant;
    }
    render(ui);
    ui.variant = previous;
}

pub struct Avatar<'a> {
    initials: &'a str,
    radius: i32,
    size: Option<(i32, i32)>,
    variant: Option<Variant>,
}
impl<'a> Avatar<'a> {
    pub fn new(initials: &'a str) -> Self {
        Self {
            initials,
            radius: 29,
            size: None,
            variant: None,
        }
    }
    pub fn radius(mut self, radius: i32) -> Self {
        self.radius = radius;
        self
    }
    pub fn initials(mut self, initials: &'a str) -> Self {
        self.initials = initials;
        self
    }
    pub fn size(mut self, width: i32, height: i32) -> Self {
        self.size = Some((width, height));
        self
    }
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        with_variant(ui, self.variant, |ui| {
            ui.avatar_rounded(sized(rect, self.size), self.initials, self.radius)
        });
    }
}
pub struct Badge {
    value: u32,
    max: u32,
    show_zero: bool,
    variant: Option<Variant>,
}
impl Badge {
    pub fn new(value: u32) -> Self {
        Self {
            value,
            max: 99,
            show_zero: true,
            variant: None,
        }
    }
    pub fn value(mut self, value: u32) -> Self {
        self.value = value;
        self
    }
    pub fn max(mut self, max: u32) -> Self {
        self.max = max;
        self
    }
    pub fn show_zero(mut self, show: bool) -> Self {
        self.show_zero = show;
        self
    }
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        if self.value == 0 && !self.show_zero {
            return;
        }
        with_variant(ui, self.variant, |ui| {
            ui.count_badge(rect, self.value, self.max)
        });
    }
}
pub struct Tag<'a> {
    text: &'a str,
    remove: Option<Action>,
    variant: Option<Variant>,
    size: Option<(i32, i32)>,
}
impl<'a> Tag<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            remove: None,
            variant: None,
            size: None,
        }
    }
    pub fn text(mut self, text: &'a str) -> Self {
        self.text = text;
        self
    }
    pub fn remove(mut self, action: Option<Action>) -> Self {
        self.remove = action;
        self
    }
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = Some(variant);
        self
    }
    pub fn size(mut self, width: i32, height: i32) -> Self {
        self.size = Some((width, height));
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        with_variant(ui, self.variant, |ui| {
            ui.tag(sized(rect, self.size), self.text, self.remove)
        });
    }
}

macro_rules! text_token {
    ($name:ident, $kind:ident) => {
        pub struct $name<'a> {
            text: &'a str,
            action: Option<Action>,
            variant: Option<Variant>,
            size: Option<(i32, i32)>,
        }
        impl<'a> $name<'a> {
            pub fn new(text: &'a str) -> Self {
                Self {
                    text,
                    action: None,
                    variant: None,
                    size: None,
                }
            }
            pub fn text(mut self, text: &'a str) -> Self {
                self.text = text;
                self
            }
            pub fn action(mut self, action: Option<Action>) -> Self {
                self.action = action;
                self
            }
            pub fn variant(mut self, variant: Variant) -> Self {
                self.variant = Some(variant);
                self
            }
            pub fn size(mut self, width: i32, height: i32) -> Self {
                self.size = Some((width, height));
                self
            }
            pub fn show(self, ui: &mut Ui, rect: Rect) {
                with_variant(ui, self.variant, |ui| {
                    ui.token(
                        sized(rect, self.size),
                        crate::widgets::Token::$kind,
                        self.text,
                        self.action,
                    )
                });
            }
        }
    };
}
text_token!(Marker, Marker);
text_token!(Shortcut, Shortcut);
text_token!(Link, Link);
text_token!(Attachment, Attachment);

macro_rules! activity {
    ($name:ident, $kind:ident) => {
        pub struct $name {
            phase: usize,
            color: crate::Fill,
            size: Option<(i32, i32)>,
            running: bool,
        }
        impl $name {
            pub fn new() -> Self {
                Self {
                    phase: 0,
                    color: crate::Fill::Blue,
                    size: None,
                    running: true,
                }
            }
            pub fn phase(mut self, phase: usize) -> Self {
                self.phase = phase;
                self
            }
            pub fn color(mut self, color: crate::Fill) -> Self {
                self.color = color;
                self
            }
            pub fn size(mut self, width: i32, height: i32) -> Self {
                self.size = Some((width, height));
                self
            }
            pub fn running(mut self, running: bool) -> Self {
                self.running = running;
                self
            }
            pub fn show(self, ui: &mut Ui, rect: Rect) {
                ui.activity_with_color(
                    sized(rect, self.size),
                    crate::widgets::Activity::$kind,
                    if self.running { self.phase } else { 0 },
                    self.color,
                );
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}
activity!(Spinner, Spinner);
activity!(Skeleton, Skeleton);
activity!(Shimmer, Shimmer);

macro_rules! surface {
    ($name:ident, $kind:ident) => {
        pub struct $name<'a> {
            title: &'a str,
            body: &'a str,
            actions: &'a [crate::widgets::Choice<'a>],
            variant: Option<Variant>,
            inset: i32,
        }
        impl<'a> $name<'a> {
            pub fn new(title: &'a str) -> Self {
                Self {
                    title,
                    body: "",
                    actions: &[],
                    variant: None,
                    inset: 0,
                }
            }
            pub fn body(mut self, body: &'a str) -> Self {
                self.body = body;
                self
            }
            pub fn actions(mut self, actions: &'a [crate::widgets::Choice<'a>]) -> Self {
                self.actions = actions;
                self
            }
            pub fn variant(mut self, variant: Variant) -> Self {
                self.variant = Some(variant);
                self
            }
            pub fn inset(mut self, inset: i32) -> Self {
                self.inset = inset.max(0);
                self
            }
            pub fn show(self, ui: &mut Ui, rect: Rect) {
                let inset = self.inset.min(rect[2].max(0) / 2).min(rect[3].max(0) / 2);
                let rect = [
                    rect[0] + inset,
                    rect[1] + inset,
                    rect[2] - 2 * inset,
                    rect[3] - 2 * inset,
                ];
                with_variant(ui, self.variant, |ui| {
                    ui.surface(
                        rect,
                        crate::widgets::Surface::$kind,
                        self.title,
                        self.body,
                        self.actions,
                    )
                });
            }
        }
    };
}
surface!(Empty, Empty);
surface!(Bubble, Bubble);

pub struct Disclosure<'a> {
    label: &'a str,
    action: Action,
    expanded: bool,
    enabled: bool,
    height: Option<i32>,
}
impl<'a> Disclosure<'a> {
    pub fn new(label: &'a str, action: Action) -> Self {
        Self {
            label,
            action,
            expanded: false,
            enabled: true,
            height: None,
        }
    }
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn height(mut self, height: i32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn show(self, ui: &mut Ui, mut rect: Rect) {
        if let Some(height) = self.height {
            rect[3] = rect[3].min(height.max(0));
        }
        if self.enabled {
            ui.disclosure(rect, self.label, self.action, self.expanded);
        } else {
            ui.text(rect, self.label, crate::Style::Muted);
        }
    }
}
pub struct Accordion<'a> {
    choices: &'a [crate::widgets::Choice<'a>],
    selected: Option<usize>,
    body: &'a str,
    max_items: Option<usize>,
    inset: i32,
}
impl<'a> Accordion<'a> {
    pub fn new(choices: &'a [crate::widgets::Choice<'a>]) -> Self {
        Self {
            choices,
            selected: None,
            body: "",
            max_items: None,
            inset: 0,
        }
    }
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn max_items(mut self, max: usize) -> Self {
        self.max_items = Some(max);
        self
    }
    pub fn inset(mut self, inset: i32) -> Self {
        self.inset = inset.max(0);
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        let inset = self.inset.min(rect[2].max(0) / 2).min(rect[3].max(0) / 2);
        let rect = [
            rect[0] + inset,
            rect[1] + inset,
            rect[2] - inset * 2,
            rect[3] - inset * 2,
        ];
        let choices = &self.choices[..self
            .max_items
            .unwrap_or(self.choices.len())
            .min(self.choices.len())];
        ui.accordion(
            rect,
            choices,
            self.selected.filter(|i| *i < choices.len()),
            self.body,
        );
    }
}
