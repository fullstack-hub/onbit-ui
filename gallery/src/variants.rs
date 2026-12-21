use super::*;

impl Demo {
    pub(super) fn implementation(&self) -> &'static str {
        let platform = |mac, win, gtk| match std::env::consts::OS {
            "macos" => mac,
            "windows" => win,
            _ => gtk,
        };
        match self.id {
            "ui.button" => platform("NSButton", "Win32 BUTTON / owner-drawn", "GtkButton"),
            "ui.check" => platform("NSButton / checkbox", "Win32 checkbox", "GtkCheckButton"),
            "ui.radio" => platform("NSButton / radio", "Win32 radio button", "GtkRadioButton"),
            "ui.switch" => platform("NSSwitch", "Onbit / Win32 checkbox", "GtkSwitch"),
            "ui.calendar" => platform("NSDatePicker", "SysMonthCal32", "GtkCalendar"),
            "ui.tree" => platform("NSOutlineView", "SysTreeView32", "GtkTreeView"),
            "ui.field" => platform("NSTextField", "Win32 EDIT", "GtkEntry"),
            "ui.password" => platform(
                "NSSecureTextField",
                "Win32 password edit",
                "GtkEntry / password",
            ),
            "ui.lines" => platform("NSTextView", "Win32 multiline edit", "GtkTextView"),
            "ui.slider" => platform("NSSlider", "Win32 trackbar", "GtkScale"),
            "ui.progress" => platform("NSProgressIndicator", "Win32 progress", "GtkProgressBar"),
            "ui.dialog" => platform("NSAlert", "MessageBoxW", "GtkMessageDialog"),
            "ui.file" => platform("NSOpenPanel", "System file picker", "GTK file chooser"),
            "ui.popup" => platform("NSMenu", "Win32 popup menu", "GtkMenu"),
            "ui.clipboard" => "System clipboard",
            "ui.icons" => platform("SF Symbols", "Segoe + GDI", "GTK theme + Cairo"),
            "ui.row" | "ui.column" | "ui.grid" | "ui.split" | "ui.dock" => "Onbit layout",
            "ui.bar" | "ui.scatter" | "ui.canvas" | "ui.image" => "Onbit graphics",
            "ui.sheet" | "ui.popover" | "ui.tooltip" | "ui.notification" | "ui.alert"
            | "ui.hover_card" => "Onbit / inline surface",
            _ => "Onbit composite",
        }
    }
    pub(super) fn options(&self) -> &'static [&'static str] {
        match self.id {
            "ui.calendar" => &["System", "Month grid"],
            "ui.radio" => &["Horizontal", "Vertical"],
            "ui.switch" => &["Control first", "Label first"],
            "ui.canvas" | "ui.spinner" | "ui.bar" | "ui.scatter" => &["Primary", "Secondary"],
            "ui.grid" => &["3 columns", "2 columns"],
            "ui.column" | "ui.row" | "ui.number" | "ui.stepper" | "ui.field" | "ui.password"
            | "ui.slider" | "ui.progress" | "ui.select" | "ui.combo" | "ui.check" | "ui.icons"
            | "ui.time" | "ui.lines" | "ui.color" | "ui.description" | "ui.text" | "ui.table"
            | "ui.virtual" | "ui.tree" | "ui.pagination" | "ui.image" | "ui.clipboard"
            | "ui.code" => &["Regular", "Compact"],
            "ui.tabs" | "ui.sidebar" | "ui.breadcrumb" | "ui.command" | "ui.menu" | "ui.alert"
            | "ui.sheet" | "ui.popover" | "ui.hover_card" | "ui.tooltip" | "ui.notification"
            | "ui.group" | "ui.empty" | "ui.bubble" | "ui.avatar" | "ui.badge" | "ui.tag"
            | "ui.marker" | "ui.shortcut" | "ui.link" | "ui.attachment" => {
                &["Default", "Soft", "Outline", "Filled"]
            }
            _ => &[],
        }
    }
}
impl Gallery {
    pub(super) fn option(&self) -> usize {
        self.state.get("variant").parse().unwrap_or_default()
    }
    pub(super) fn variant(&self) -> Variant {
        match self.demo().options().get(self.option()).copied() {
            Some("Soft") => Variant::Soft,
            Some("Filled") => Variant::Filled,
            Some("Outline") => Variant::Outline,
            _ => Variant::Default,
        }
    }
}
