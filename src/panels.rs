//! Typed builders for navigation and surface components.
use crate::{
    Politeness, Ui,
    widgets::{Choice, Navigation, Rect, Surface},
};

macro_rules! navigation {
    ($name:ident) => {
        pub struct $name<'a> {
            entries: &'a [Choice<'a>],
            selected: Option<usize>,
            show_selection: bool,
            inset: i32,
            skip: usize,
            limit: usize,
        }
        impl<'a> $name<'a> {
            pub fn new(entries: &'a [Choice<'a>]) -> Self {
                Self {
                    entries,
                    selected: None,
                    show_selection: true,
                    inset: 0,
                    skip: 0,
                    limit: usize::MAX,
                }
            }
            pub fn selected(mut self, selected: Option<usize>) -> Self {
                self.selected = selected;
                self
            }
            /// Controls whether the selected item is highlighted.
            pub fn show_selection(mut self, value: bool) -> Self {
                self.show_selection = value;
                self
            }
            /// Adds horizontal inset inside the supplied rectangle.
            pub fn inset(mut self, value: i32) -> Self {
                self.inset = value.max(0);
                self
            }
            /// Number of leading entries to omit from the visible navigation.
            pub fn skip(mut self, count: usize) -> Self {
                self.skip = count;
                self
            }
            /// Maximum number of visible entries.
            pub fn limit(mut self, count: usize) -> Self {
                self.limit = count;
                self
            }
            pub fn show(self, ui: &mut Ui, rect: Rect) {
                let start = self.skip.min(self.entries.len());
                let end = start.saturating_add(self.limit).min(self.entries.len());
                let [x, y, w, h] = rect;
                let inset = self.inset.min(w.max(0) / 2);
                ui.navigation(
                    [x + inset, y, w - 2 * inset, h],
                    Navigation::$name,
                    &self.entries[start..end],
                    if self.show_selection {
                        self.selected
                    } else {
                        None
                    },
                );
            }
        }
    };
}
navigation!(Tabs);
navigation!(Toolbar);
navigation!(Sidebar);
navigation!(Breadcrumb);
navigation!(Menu);

pub struct Command<'a> {
    entries: &'a [Choice<'a>],
    selected: Option<usize>,
    show_selection: bool,
    inset: i32,
    skip: usize,
    limit: usize,
    search_icon: bool,
}
impl<'a> Command<'a> {
    pub fn new(entries: &'a [Choice<'a>]) -> Self {
        Self {
            entries,
            selected: None,
            show_selection: true,
            inset: 0,
            skip: 0,
            limit: usize::MAX,
            search_icon: true,
        }
    }
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }
    /// Controls whether the selected item is highlighted.
    pub fn show_selection(mut self, value: bool) -> Self {
        self.show_selection = value;
        self
    }
    /// Adds horizontal inset inside the supplied rectangle.
    pub fn inset(mut self, value: i32) -> Self {
        self.inset = value.max(0);
        self
    }
    /// Number of leading entries to omit from the visible navigation.
    pub fn skip(mut self, count: usize) -> Self {
        self.skip = count;
        self
    }
    /// Maximum number of visible entries.
    pub fn limit(mut self, count: usize) -> Self {
        self.limit = count;
        self
    }
    pub fn search_icon(mut self, visible: bool) -> Self {
        self.search_icon = visible;
        self
    }
    pub fn show_search_field(&self, ui: &mut Ui, rect: Rect, placeholder: &str, key: &str) {
        let [x, y, w, h] = rect;
        let offset = if self.search_icon && w >= 32 {
            ui.icon(
                [x + 1, y + 5, 20, 20],
                crate::Icon::Search,
                crate::Style::Muted,
            );
            32
        } else {
            0
        };
        ui.field([x + offset, y, w - offset, h], placeholder, key, false);
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        let start = self.skip.min(self.entries.len());
        let end = start.saturating_add(self.limit).min(self.entries.len());
        let [x, y, w, h] = rect;
        let inset = self.inset.min(w.max(0) / 2);
        ui.navigation(
            [x + inset, y, w - 2 * inset, h],
            Navigation::Command,
            &self.entries[start..end],
            if self.show_selection {
                self.selected
            } else {
                None
            },
        );
    }
}

pub struct Alert<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
    action_limit: usize,
    live: Option<(&'a str, Politeness)>,
}
impl<'a> Alert<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
            action_limit: usize::MAX,
            live: None,
        }
    }
    /// Have screen readers speak the shown title and body when they appear or
    /// change. See [`Ui::live_region`] for `key`.
    pub fn live(mut self, key: &'a str, politeness: Politeness) -> Self {
        self.live = Some((key, politeness));
        self
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn action_limit(mut self, limit: usize) -> Self {
        self.action_limit = limit;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        let title = if self.show_title { self.title } else { "" };
        let body = if self.show_body { self.body } else { "" };
        if let Some((key, politeness)) = self.live {
            let shown: Vec<_> = [title, body]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            ui.live_region(key, shown.join("\n"), politeness);
        }
        ui.surface(
            rect,
            Surface::Alert,
            title,
            body,
            &self.actions[..self.action_limit.min(self.actions.len())],
        );
    }
}

pub struct Sheet<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
    width: Option<i32>,
}
impl<'a> Sheet<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
            width: None,
        }
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn width(mut self, width: i32) -> Self {
        self.width = Some(width.max(0));
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        let [x, y, w, h] = rect;
        let width = self.width.unwrap_or(w).clamp(0, w.max(0));
        let rect = [x + w - width, y, width, h];
        ui.surface(
            rect,
            Surface::Sheet,
            if self.show_title { self.title } else { "" },
            if self.show_body { self.body } else { "" },
            self.actions,
        );
    }
}

pub struct Popover<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
    offset_x: i32,
}
impl<'a> Popover<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
            offset_x: 0,
        }
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn offset_x(mut self, offset: i32) -> Self {
        self.offset_x = offset;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        let [x, y, w, h] = rect;
        let rect = [x.saturating_add(self.offset_x), y, w, h];
        ui.surface(
            rect,
            Surface::Popover,
            if self.show_title { self.title } else { "" },
            if self.show_body { self.body } else { "" },
            self.actions,
        );
    }
}

pub struct HoverCard<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
    trigger_style: crate::Button,
    hover: Option<(String, crate::Action)>,
}
impl<'a> HoverCard<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
            trigger_style: crate::Button::Normal,
            hover: None,
        }
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn trigger_style(mut self, style: crate::Button) -> Self {
        self.trigger_style = style;
        self
    }
    pub fn hover(mut self, enter: impl Into<String>, leave: crate::Action) -> Self {
        self.hover = Some((enter.into(), leave));
        self
    }
    pub fn hover_enabled(
        mut self,
        enabled: bool,
        enter: impl Into<String>,
        leave: crate::Action,
    ) -> Self {
        self.hover = enabled.then(|| (enter.into(), leave));
        self
    }
    pub fn show_trigger(&self, ui: &mut Ui, rect: Rect, label: &str, action: crate::Action) {
        ui.button(rect, label, action, self.trigger_style);
        if let Some((enter, leave)) = &self.hover {
            ui.gestures.push(crate::Gesture::Hover {
                enter: enter.clone(),
                leave: leave.clone(),
            });
        }
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.surface(
            rect,
            Surface::HoverCard,
            if self.show_title { self.title } else { "" },
            if self.show_body { self.body } else { "" },
            self.actions,
        );
    }
}

pub struct Tooltip<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
    trigger_style: crate::Button,
    hover: Option<(String, crate::Action)>,
}
impl<'a> Tooltip<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
            trigger_style: crate::Button::Normal,
            hover: None,
        }
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn trigger_style(mut self, style: crate::Button) -> Self {
        self.trigger_style = style;
        self
    }
    pub fn hover(mut self, enter: impl Into<String>, leave: crate::Action) -> Self {
        self.hover = Some((enter.into(), leave));
        self
    }
    pub fn hover_enabled(
        mut self,
        enabled: bool,
        enter: impl Into<String>,
        leave: crate::Action,
    ) -> Self {
        self.hover = enabled.then(|| (enter.into(), leave));
        self
    }
    pub fn show_trigger(&self, ui: &mut Ui, rect: Rect, label: &str, action: crate::Action) {
        ui.button(rect, label, action, self.trigger_style);
        if let Some((enter, leave)) = &self.hover {
            ui.gestures.push(crate::Gesture::Hover {
                enter: enter.clone(),
                leave: leave.clone(),
            });
        }
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.surface(
            rect,
            Surface::Tooltip,
            if self.show_title { self.title } else { "" },
            if self.show_body { self.body } else { "" },
            self.actions,
        );
    }
}

pub struct Notification<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
    offset_x: i32,
}
impl<'a> Notification<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
            offset_x: 0,
        }
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn offset_x(mut self, offset: i32) -> Self {
        self.offset_x = offset;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        let [x, y, w, h] = rect;
        let rect = [x.saturating_add(self.offset_x), y, w, h];
        ui.surface(
            rect,
            Surface::Notification,
            if self.show_title { self.title } else { "" },
            if self.show_body { self.body } else { "" },
            self.actions,
        );
    }
}

pub struct Group<'a> {
    title: &'a str,
    body: &'a str,
    actions: &'a [Choice<'a>],
    show_body: bool,
    show_title: bool,
}
impl<'a> Group<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            body: "",
            actions: &[],
            show_body: true,
            show_title: true,
        }
    }
    pub fn body(mut self, body: &'a str) -> Self {
        self.body = body;
        self
    }
    pub fn actions(mut self, actions: &'a [Choice<'a>]) -> Self {
        self.actions = actions;
        self
    }
    pub fn show_body(mut self, value: bool) -> Self {
        self.show_body = value;
        self
    }
    pub fn show_title(mut self, value: bool) -> Self {
        self.show_title = value;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.surface(
            rect,
            Surface::Group,
            if self.show_title { self.title } else { "" },
            if self.show_body { self.body } else { "" },
            self.actions,
        );
    }
}

/// Configuration for a platform confirmation dialog and its trigger.
pub struct Dialog<'a> {
    title: &'a str,
    message: &'a str,
    confirm_label: &'a str,
    cancel_label: &'a str,
    trigger_style: crate::Button,
}
impl<'a> Dialog<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            message: "",
            confirm_label: "Confirm",
            cancel_label: "Cancel",
            trigger_style: crate::Button::Normal,
        }
    }
    pub fn message(mut self, message: &'a str) -> Self {
        self.message = message;
        self
    }
    pub fn confirm_label(mut self, label: &'a str) -> Self {
        self.confirm_label = label;
        self
    }
    pub fn cancel_label(mut self, label: &'a str) -> Self {
        self.cancel_label = label;
        self
    }
    pub fn trigger_style(mut self, style: crate::Button) -> Self {
        self.trigger_style = style;
        self
    }
    pub fn show_trigger(&self, ui: &mut Ui, rect: Rect, label: &str, action: crate::Action) {
        ui.button(rect, label, action, self.trigger_style);
    }
    pub fn confirm(&self) -> Result<bool, String> {
        crate::services::confirm(
            self.title,
            self.message,
            self.confirm_label,
            self.cancel_label,
        )
    }
}
