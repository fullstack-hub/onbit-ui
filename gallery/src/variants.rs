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
            "ui.look" => platform(
                "NSButton / NSTextField",
                "Owner-drawn BUTTON / EDIT",
                "GTK CSS",
            ),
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
            "ui.menu_bar" => platform("NSMenu main menu", "Win32 HMENU", "GtkMenuBar"),
            "ui.font" => platform("NSFont", "GDI font", "Pango font"),
            "ui.gradient" => platform("CAGradientLayer", "GDI bitmap", "GTK CSS gradient"),
            "ui.clipboard" => "System clipboard",
            "ui.popup_window" => platform("NSPanel", "Win32 popup window", "Undecorated GtkWindow"),
            "ui.title_bar" => platform(
                "NSWindow full size content",
                "Win32 extended frame",
                "GTK client decorations",
            ),
            "ui.cursor" => platform("NSCursor", "Win32 system cursor", "GdkCursor"),
            "ui.text_input" => platform("NSTextInputClient", "IMM32", "GtkIMContext"),
            "ui.animation" => platform("CADisplayLink", "DWM composition", "GdkFrameClock"),
            "ui.native" => platform("NSView", "Win32 child window", "GtkDrawingArea"),
            "ui.scroll" => platform("NSScrollView", "Win32 scroll bars", "GtkScrolledWindow"),
            "ui.icons" => platform("SF Symbols", "Segoe + GDI", "GTK theme + Cairo"),
            "ui.row" | "ui.column" | "ui.grid" | "ui.split" | "ui.dock" => "Onbit layout",
            "ui.bar" | "ui.scatter" | "ui.canvas" | "ui.image" | "ui.pictures" => "Onbit graphics",
            "ui.sheet" | "ui.popover" | "ui.tooltip" | "ui.notification" | "ui.alert"
            | "ui.hover_card" => "Onbit / inline surface",
            _ => "Onbit composite",
        }
    }
    pub(super) fn options(&self) -> &'static [&'static str] {
        match self.id {
            "ui.calendar" => &["System", "Month grid"],
            "ui.radio" => &["Horizontal", "Vertical"],
            "ui.scroll" => &["Vertical", "Horizontal"],
            "ui.switch" => &["Control first", "Label first"],
            "ui.canvas" | "ui.spinner" | "ui.bar" | "ui.scatter" => &["Primary", "Secondary"],
            "ui.grid" => &["3 columns", "2 columns"],
            "ui.button" => &["Buttons", "Card"],
            "ui.popup_window" => &["Normal level", "Always on top"],
            "ui.column" | "ui.row" | "ui.number" | "ui.stepper" | "ui.field" | "ui.password"
            | "ui.slider" | "ui.progress" | "ui.select" | "ui.combo" | "ui.check" | "ui.icons"
            | "ui.time" | "ui.lines" | "ui.color" | "ui.description" | "ui.text" | "ui.table"
            | "ui.virtual" | "ui.rows" | "ui.tree" | "ui.pagination" | "ui.image"
            | "ui.pictures" | "ui.clipboard" | "ui.code" | "ui.native" => &["Regular", "Compact"],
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

impl Demo {
    pub(super) fn settings(&self) -> &'static [&'static str] {
        if self.id == "ui.carousel" {
            return &["Inside arrows", "Hide page"];
        }
        [
            forms::settings,
            data::settings,
            showcase::settings,
            layout::settings,
            native::settings,
            editor::settings,
            motion::settings,
            rows::settings,
            surfaces::settings,
            surfaces::extra_settings,
        ]
        .into_iter()
        .map(|lookup| lookup(self.id))
        .find(|labels| !labels.is_empty())
        .unwrap_or_default()
    }
}
impl Gallery {
    pub(super) fn interval(&self) -> u32 {
        self.state.get("interval_ms").parse().unwrap_or_default()
    }
    pub(super) fn configured(&self, mut code: String) -> String {
        let mut bindings = String::new();
        for (i, label) in self.demo().settings().iter().enumerate() {
            let key = format!("setting.{i}");
            let probe = format!("s.on({key:?})");
            if !code.contains(&probe) {
                continue;
            }
            let name = label
                .to_ascii_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
            let name = if name.starts_with(|c: char| c.is_ascii_digit()) {
                format!("use_{name}")
            } else {
                name
            };
            if let Some(pos) = code.find("\n}\n\nfn ") {
                let helpers = code.split_off(pos);
                code = code.replace(&probe, &name);
                code.push_str(
                    &helpers.replace(&probe, if self.state.on(&key) { "true" } else { "false" }),
                );
            } else {
                code = code.replace(&probe, &name);
            }
            bindings.push_str(&format!("let {name} = {};\n", self.state.on(&key)));
        }
        if code.starts_with("fn ") {
            if let Some(pos) = code.find("{\n") {
                code.insert_str(
                    pos + 2,
                    &bindings
                        .lines()
                        .map(|line| format!("    {line}\n"))
                        .collect::<String>(),
                );
            }
        } else {
            code.insert_str(0, &bindings);
        }
        code.replace(
            "!s.on(\"hide_caption\")",
            if self.state.on("hide_caption") {
                "false"
            } else {
                "true"
            },
        )
        .replace(
            "s.get(\"interval_ms\").parse().unwrap_or(0)",
            &self.interval().to_string(),
        )
    }
}
