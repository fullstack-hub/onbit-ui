//! Colors and corners that the application chose, as the style sheet of each
//! native widget. GTK draws the pressed and the focused state by itself. The
//! state under the pointer is a class, so that a card keeps it over its own
//! smaller buttons, which GTK counts as leaving the card.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_set_margin_end(widget: Ptr, margin: i32);
    fn gtk_widget_create_pango_layout(widget: Ptr, text: Str) -> Ptr;
    fn gtk_widget_get_allocated_width(widget: Ptr) -> i32;
    fn gtk_widget_is_focus(widget: Ptr) -> i32;
    fn gtk_widget_queue_draw(widget: Ptr);
}
#[link(name = "pango-1.0")]
unsafe extern "C" {
    fn pango_layout_set_width(layout: Ptr, width: i32);
    fn pango_layout_set_wrap(layout: Ptr, wrap: i32);
    fn pango_layout_set_ellipsize(layout: Ptr, mode: i32);
    fn pango_layout_get_pixel_size(layout: Ptr, width: *mut i32, height: *mut i32);
}
#[link(name = "pangocairo-1.0")]
unsafe extern "C" {
    fn pango_cairo_show_layout(context: Ptr, layout: Ptr);
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_set_source_rgb(context: Ptr, red: f64, green: f64, blue: f64);
    fn cairo_move_to(context: Ptr, x: f64, y: f64);
}

const HOVERED: &CStr = c"onbit-hovered";
const FOCUSED: &CStr = c"onbit-focused";

fn colors(paint: Paint) -> String {
    let fill = match paint.fill {
        Some(rgb) => format!("background:#{rgb:06x};"),
        None => "background:transparent;".into(),
    };
    // The second unit of a wide edge lies inside, so the content stays put.
    let (edge, inner) = match paint.border {
        Some((rgb, width)) => (
            format!("#{rgb:06x}"),
            if width > 1 {
                format!("inset 0 0 0 1px #{rgb:06x}")
            } else {
                "none".into()
            },
        ),
        None => ("transparent".into(), "none".into()),
    };
    format!(
        "{fill}border-color:{edge};box-shadow:{inner};color:#{:06x};",
        paint.ink
    )
}

/// The rules of one node for every state. GTK's own rules for hovered and
/// inactive windows have a lower priority.
fn rules(node: &str, painted: &Painted, focus: &str) -> String {
    let radius = painted.radius;
    let font = crate::fonts::css(painted.font);
    let mut css = format!(
        "{node} {{min-height:0;min-width:0;padding:0;margin:0;transition:none;text-shadow:none;{font}\
         border-width:1px;border-style:solid;border-radius:{radius}px;-gtk-outline-radius:{radius}px;"
    );
    css.push_str(&colors(painted.at(Held::default())));
    css.push('}');
    // From the weakest to the strongest, for every combination.
    for state in 1..8 {
        let held = Held {
            focused: state & 1 != 0,
            hovered: state & 2 != 0,
            pressed: state & 4 != 0,
        };
        let part = |on: bool, name: &str| if on { name.to_owned() } else { String::new() };
        // A button shows its focus only while the keyboard moves it.
        let before = if held.focused && node.ends_with("button") {
            cues::KEYBOARD
        } else {
            ""
        };
        let selector = [
            part(held.hovered, ".onbit-hovered"),
            part(held.pressed, ":active"),
            part(held.focused, focus),
        ]
        .concat();
        let colors = colors(painted.at(held));
        css.push_str(&format!(" {before}{node}{selector} {{{colors}}}"));
    }
    if painted.own_ring {
        css.push_str(&format!(" {node}{focus} {{outline:none;}}"));
    }
    css
}

impl Host {
    pub(super) unsafe fn look_button(&mut self, widget: Ptr, style: Button, painted: &Painted) {
        let css = rules("button", painted, ":focus");
        self.css_with(widget, &css, || css.clone());
        let label = gtk_bin_get_child(widget);
        let [before, after] = painted.padding.map(|space| (space - 1).max(0));
        let row = matches!(style, Button::Row | Button::ActiveRow);
        gtk_label_set_xalign(label, if row { 0. } else { 0.5 });
        gtk_widget_set_margin_start(label, before);
        gtk_widget_set_margin_end(label, after);
    }

    pub(super) unsafe fn look_node(&mut self, widget: Ptr, node: &str, painted: &Painted) {
        let css = rules(node, painted, ":focus");
        self.css_with(widget, &css, || css.clone());
    }

    pub(super) unsafe fn look_entry(&mut self, widget: Ptr, painted: &Painted) {
        let [before, after] = painted.padding.map(|space| (space - 1).max(0));
        let ink = painted.at(Held::default()).ink;
        let css = format!(
            "@define-color placeholder_text_color #{:06x}; {} entry {{padding:0 {after}px 0 {before}px;caret-color:#{ink:06x};}}",
            painted.hint,
            rules("entry", painted, ":focus"),
        );
        self.css_with(widget, &css, || css.clone());
    }

    pub(super) unsafe fn look_area(&mut self, widget: Ptr, painted: &Painted) {
        let css = rules("scrolledwindow", painted, ".onbit-focused");
        self.css_with(widget, &css, || css.clone());
        let ink = painted.at(Held::default()).ink;
        let font = crate::fonts::css(painted.font);
        let css = format!(
            "textview, textview text {{{font}background:transparent;color:#{ink:06x};caret-color:#{ink:06x};}} textview:focus {{outline:none;}}"
        );
        self.css_with(gtk_bin_get_child(widget), &css, || css.clone());
    }

    /// The colors of a check box or radio button that is on.
    pub(super) unsafe fn look_mark(&mut self, widget: Ptr, ui: &Ui, index: usize) {
        let node = match ui.items[index].kind {
            Kind::Check(_) => "check",
            _ => "radio",
        };
        // An empty sheet leaves the control to the theme.
        let mut css = ui.look_accent(index).map_or(String::new(), |(fill, mark)| {
            format!(
                "{node}:checked, check:indeterminate {{background-image:none;background-color:#{fill:06x};border-color:#{fill:06x};color:#{mark:06x};}}"
            )
        });
        if let Some((fill, line)) = ui.look_box(index) {
            // 16 pixels with the border, in every state.
            css += &format!(
                " check {{min-width:14px;min-height:14px;border-width:1px;border-radius:5px;}} check:not(:checked):not(:indeterminate) {{background-image:none;background-color:#{fill:06x};border-color:#{line:06x};box-shadow:none;}}"
            );
        }
        self.css_with(widget, &css, || css.clone());
    }

    /// Mark what the pointer is over. Nothing runs while the pointer rests.
    pub(super) unsafe fn hover(&mut self) {
        if self.ui.looks.is_empty() {
            self.hovered.clear();
            return;
        }
        let over = match self.pointer {
            Some((x, y)) => self.ui.hovered(x, y),
            None => Vec::new(),
        };
        let over: Vec<Ptr> = over.iter().map(|&index| self.widgets[index]).collect();
        // A widget from an earlier render can be gone.
        let known = |widget: &Ptr| self.widgets.contains(widget);
        for &widget in self.hovered.iter().filter(|widget| known(widget)) {
            if !over.contains(&widget) {
                mark(widget, HOVERED, false);
            }
        }
        for &widget in over.iter().filter(|widget| !self.hovered.contains(widget)) {
            mark(widget, HOVERED, true);
        }
        self.hovered = over;
    }
}

unsafe fn mark(widget: Ptr, class: &CStr, on: bool) {
    let context = gtk_widget_get_style_context(widget);
    if on {
        gtk_style_context_add_class(context, class.as_ptr());
    } else {
        gtk_style_context_remove_class(context, class.as_ptr());
    }
}

/// How far a shadow reaches to the left, top, right and bottom. GTK gives each
/// widget of an overlay a window of its own, which has to contain the shadow.
fn reach(shadow: Shadow) -> [i32; 4] {
    let [x, y] = shadow.offset;
    let blur = shadow.blur.max(0);
    [blur - x, blur - y, blur + x, blur + y].map(|side| side.max(0))
}

/// The box that a widget gets, with its shadow.
pub(super) fn slot(ui: &Ui, index: usize) -> [i32; 4] {
    let [x, y, w, h] = ui.place(index).1;
    match ui.shadows.get(&index) {
        Some(&shadow) => {
            let [left, top, right, bottom] = reach(shadow);
            [x - left, y - top, w + left + right, h + top + bottom]
        }
        None => [x, y, w, h],
    }
}

pub(super) fn shadow_css(shadow: Shadow) -> String {
    let [left, top, right, bottom] = reach(shadow);
    let [red, green, blue] = [16, 8, 0].map(|shift| (shadow.color >> shift) & 255);
    let [x, y] = shadow.offset;
    // GTK takes the length as the deviation of the blur, half of its reach.
    format!(
        "margin:{top}px {right}px {bottom}px {left}px;box-shadow:{x}px {y}px {}px rgba({red},{green},{blue},{});",
        shadow.blur.max(0) / 2,
        shadow.opacity.clamp(0., 1.),
    )
}

const HINT: &CStr = c"onbit-hint";

struct Hint {
    text: CString,
    color: u32,
}

unsafe extern "C" fn free_hint(hint: Ptr) {
    drop(Box::from_raw(hint.cast::<Hint>()));
}

/// GTK 3 has no placeholder for a text view, so draw one over an empty text.
unsafe extern "C" fn draw_hint(view: Ptr, context: Ptr, _: Ptr) -> i32 {
    let hint = g_object_get_data(view, HINT.as_ptr()).cast::<Hint>();
    let Some(hint) = hint.as_ref() else { return 0 };
    if !editing::blank(view) {
        return 0;
    }
    let layout = gtk_widget_create_pango_layout(view, hint.text.as_ptr());
    let width = (gtk_widget_get_allocated_width(view) - 16).max(1);
    pango_layout_set_width(layout, width * 1024);
    // PANGO_WRAP_WORD_CHAR
    pango_layout_set_wrap(layout, 2);
    let part = |shift: u32| f64::from((hint.color >> shift) & 255) / 255.;
    cairo_set_source_rgb(context, part(16), part(8), part(0));
    // The margins of the text view.
    cairo_move_to(context, 8., 6.);
    pango_cairo_show_layout(context, layout);
    g_object_unref(layout);
    0
}

const COMPOSING: &CStr = c"onbit-composing";

unsafe extern "C" fn entry_preedit(entry: Ptr, text: Str, _: Ptr) {
    let composing = !text.is_null() && *text != 0;
    g_object_set_data(entry, COMPOSING.as_ptr(), composing as usize as Ptr);
}

/// GTK 3 hides the placeholder of an entry that has the focus. Keep it until
/// there is text or a composition.
unsafe extern "C" fn draw_entry_hint(entry: Ptr, context: Ptr, _: Ptr) -> i32 {
    let text = gtk_entry_get_placeholder_text(entry);
    if gtk_widget_has_focus(entry) == 0
        || gtk_entry_get_text_length(entry) != 0
        || !g_object_get_data(entry, COMPOSING.as_ptr()).is_null()
        || text.is_null()
        || *text == 0
    {
        return 0;
    }
    // The color that GTK uses without the focus. See `style_entry`.
    let mut color = [0_f64; 4];
    let style = gtk_widget_get_style_context(entry);
    let name = c"placeholder_text_color".as_ptr();
    if gtk_style_context_lookup_color(style, name, color.as_mut_ptr()) == 0 {
        return 0;
    }
    let mut area = [0_i32; 4];
    gtk_entry_get_text_area(entry, area.as_mut_ptr());
    let [x, y, width, height] = area;
    let layout = gtk_widget_create_pango_layout(entry, text);
    pango_layout_set_width(layout, width.max(1) * 1024);
    // PANGO_ELLIPSIZE_END
    pango_layout_set_ellipsize(layout, 3);
    let mut line = 0;
    pango_layout_get_pixel_size(layout, null_mut(), &mut line);
    cairo_set_source_rgb(context, color[0], color[1], color[2]);
    cairo_move_to(context, f64::from(x), f64::from(y + (height - line) / 2));
    pango_cairo_show_layout(context, layout);
    g_object_unref(layout);
    0
}

/// Draw the placeholder of a new entry also while it has the focus.
pub(super) unsafe fn watch_entry(entry: Ptr) {
    // G_CONNECT_AFTER
    for (name, callback, flags) in [
        (c"draw", draw_entry_hint as *const c_void, 1),
        (c"preedit-changed", entry_preedit as *const c_void, 0),
    ] {
        g_signal_connect_data(
            entry,
            name.as_ptr(),
            callback,
            null_mut(),
            null_mut(),
            flags,
        );
    }
}

unsafe extern "C" fn area_focus(view: Ptr, _: Ptr, _: Ptr) {
    let area = gtk_widget_get_parent(view);
    if !area.is_null() {
        mark(area, FOCUSED, gtk_widget_is_focus(view) != 0);
    }
}
#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_get_parent(widget: Ptr) -> Ptr;
    fn gtk_widget_has_focus(widget: Ptr) -> i32;
    fn gtk_entry_get_placeholder_text(entry: Ptr) -> Str;
    fn gtk_entry_get_text_length(entry: Ptr) -> u16;
    fn gtk_entry_get_text_area(entry: Ptr, area: *mut i32);
    fn gtk_style_context_lookup_color(context: Ptr, name: Str, color: *mut f64) -> i32;
}

/// Follow the state of a new text area that has a look or a hint.
pub(super) unsafe fn watch_area(widget: Ptr, ui: &Ui, index: usize) {
    let view = gtk_bin_get_child(widget);
    if ui.looks.contains_key(&index) {
        g_signal_connect_data(
            view,
            c"notify::is-focus".as_ptr(),
            area_focus as *const c_void,
            null_mut(),
            null_mut(),
            0,
        );
    }
    if ui.placeholders.contains_key(&index) {
        // G_CONNECT_AFTER
        g_signal_connect_data(
            view,
            c"draw".as_ptr(),
            draw_hint as *const c_void,
            null_mut(),
            null_mut(),
            1,
        );
    }
}

/// Apply after the states, which describe the controls.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, widgets: &[Ptr]) {
    for (&index, text) in &ui.placeholders {
        let color = ui
            .painted(index)
            .map_or(ui.theme.ink(Style::Muted), |look| look.hint);
        let view = gtk_bin_get_child(widgets[index]);
        let hint = g_object_get_data(view, HINT.as_ptr()).cast::<Hint>();
        let next = Hint {
            text: c(text),
            color,
        };
        if hint
            .as_ref()
            .is_none_or(|hint| hint.text != next.text || hint.color != color)
        {
            let next = Box::into_raw(Box::new(next)).cast();
            g_object_set_data_full(view, HINT.as_ptr(), next, free_hint);
            gtk_widget_queue_draw(view);
        }
    }
    if old.items == ui.items && old.selections == ui.selections {
        return;
    }
    // ATK asks the class of a button for its states, so tell it in words, as
    // for the choices of a list.
    let before = (0..old.items.len()).any(|index| old.is_selected(index));
    for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
        let selected = ui.is_selected(index);
        if (before || selected)
            && matches!(item.kind, Kind::Btn(_))
            && ui.picker_part(index).is_none()
            && ui.item_description(index).is_none()
            && ui.control_tooltip(index).is_none()
        {
            let accessible = gtk_widget_get_accessible(widget);
            if !accessible.is_null() {
                let text = forms::PickerPart::Option(true).description();
                let text = c(if selected { text } else { "" });
                atk_object_set_description(accessible, text.as_ptr());
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::surface_order::{open_offscreen, paint, with_host};
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_widget_get_window(widget: Ptr) -> Ptr;
        fn gtk_widget_send_focus_change(widget: Ptr, event: Ptr) -> i32;
        fn gtk_widget_set_state_flags(widget: Ptr, flags: i32, clear: i32);
    }

    const FILL: u32 = 0x204060;
    const HOVER: u32 = 0x40a040;
    const PRESS: u32 = 0xa04040;
    const EDGE: u32 = 0x00c0ff;
    const MARK: u32 = 0xc000c0;
    const BACK: u32 = 0xffffff;

    struct Model {
        open: Rc<Cell<bool>>,
        width: Rc<Cell<i32>>,
    }
    impl Application for Model {
        fn title(&self) -> &str {
            "Looks"
        }
        fn size(&self) -> (i32, i32) {
            (self.width.get(), 600)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, action: &Action) {
            if action.key() == "p:toggle" {
                self.open.set(!self.open.get());
            }
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.panel([0, 0, 800, 600], Fill::Rgb(BACK), 0);
            let look = Look::new()
                .fill(Fill::Rgb(FILL))
                .ink(Style::Color(0xffffff))
                .hovered(Shade::new().fill(Fill::Rgb(HOVER)))
                .pressed(Shade::new().fill(Fill::Rgb(PRESS)))
                .focused(Shade::new().border(Fill::Rgb(EDGE)))
                .radius(10)
                .accent(Fill::Rgb(MARK), Fill::Rgb(0xffffff));
            ui.look(look, |ui| {
                let id = Action::none().id("card");
                ui.button([20, 20, 200, 60], "", id, Button::Plain);
                let id = Action::none().id("inner");
                ui.button([180, 30, 30, 30], "", id, Button::Plain);
                let edged = look.border(Fill::Rgb(EDGE));
                ui.look(edged, |ui| {
                    ui.field([240, 20, 160, 40], "", "f", false);
                    ui.field([240, 80, 160, 40], "HHHHHHHH", "g", false);
                    ui.check([660, 60, 18, 18], "", Action::none().id("d"), false);
                    ui.placeholder("HHHHH", |ui| ui.text_area([420, 20, 160, 80], "Notes", "n"));
                });
                ui.switch([600, 20, 60, 30], "S", Action::none().id("s"), true);
                ui.check([600, 60, 18, 18], "", Action::none().id("c"), true);
            });
            let shadow = Shadow {
                blur: 20,
                offset: [0, 0],
                opacity: 1.,
                color: 0,
            };
            ui.shadow(shadow, |ui| {
                ui.panel([620, 200, 100, 100], Fill::Rgb(FILL), 0)
            });
            let area = [20, 200, 400, 120];
            ui.scroll_area(area, "page", ScrollAxes::Vertical, [0, 900], |ui, _| {
                let items: Vec<_> = (0..40)
                    .map(|n| (n.to_string(), format!("Item {n}")))
                    .collect();
                let items: Vec<_> = items.iter().map(|(a, b)| (&**a, &**b)).collect();
                let look = PickerLook {
                    list: Look::new().fill(Fill::Rgb(FILL)),
                    max_height: Some(200),
                    ..PickerLook::default()
                };
                ui.picker_look(look, |ui| {
                    ui.select([40, 220, 200, 32], "Item 30", self.open.get(), "p", &items)
                });
            });
            ui
        }
    }

    #[link(name = "gdk-3")]
    unsafe extern "C" {
        fn gdk_event_new(kind: i32) -> Ptr;
        fn gdk_event_free(event: Ptr);
    }

    #[repr(C)]
    struct FocusChange {
        kind: i32,
        window: Ptr,
        send: i8,
        entered: i16,
    }

    /// An offscreen window never has the focus of the desktop, so tell the
    /// widget, as GTK asks of containers that keep the focus by themselves.
    unsafe fn focus(widget: Ptr, entered: bool) {
        // GDK_FOCUS_CHANGE
        let event = gdk_event_new(12);
        let change = event.cast::<FocusChange>();
        // Freeing the event drops this reference.
        let window = gtk_widget_get_window(widget);
        g_object_ref(window);
        (*change).window = window;
        (*change).send = 1;
        (*change).entered = entered.into();
        gtk_widget_send_focus_change(widget, event);
        gdk_event_free(event);
    }

    unsafe fn point(window: Ptr, at: Option<(i32, i32)>) {
        with_host(window, |host| {
            host.pointer = at;
            host.hover();
        });
    }

    /// Run by the GTK test that owns the thread.
    pub(in super::super) unsafe fn looks_reach_the_widgets() {
        let (open, width) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(800)));
        let model = Model {
            open: open.clone(),
            width: width.clone(),
        };
        let window = insert_window(Box::new(model), false);
        let offscreen = open_offscreen(window);
        let pixel = paint(window, offscreen, "rest");
        assert_eq!(pixel(60, 40), FILL);
        assert_eq!(pixel(20, 20), BACK, "round corner");
        for (x, y) in [(300, 40), (500, 90)] {
            assert_eq!(pixel(x, y), FILL, "field at {x} {y}");
        }
        assert_eq!([pixel(240, 40), pixel(420, 60)], [EDGE; 2]);
        let hinted = (428..480).any(|x| (24..46).any(|y| pixel(x, y) != FILL));
        assert!(hinted, "the hint of the text area");
        let has = |left: i32, top: i32, w: i32, h: i32| {
            (left..left + w).any(|x| (top..top + h).any(|y| pixel(x, y) == MARK))
        };
        assert!(has(600, 20, 60, 30), "switch");
        // A box that is off has the outline and the fill of its look.
        let row: Vec<u32> = (655..685).map(|x| pixel(x, 69)).collect();
        let edges: Vec<usize> = (0..row.len()).filter(|&x| row[x] == EDGE).collect();
        assert_eq!(edges.len(), 2, "{row:x?}");
        assert_eq!(edges[1] - edges[0], 15, "{row:x?}");
        assert_eq!(row[edges[0] + 7], FILL);
        assert!(has(600, 60, 18, 18), "check box");
        // The shadow lies outside the box and fades out.
        let grey = |x: i32| pixel(x, 250) & 255;
        assert_eq!(pixel(621, 250), FILL);
        assert!(grey(618) < 200 && grey(610) > grey(618), "{:x}", grey(618));
        assert!(grey(595) > 0xf0, "{:x}", grey(595));

        // An entry keeps its placeholder with the focus, until a composition.
        let entry = with_host(window, |host| {
            let index = host.ui.items.iter().position(|item| item.action == "g");
            host.widgets[index.unwrap()]
        });
        focus(entry, true);
        for composing in [false, true] {
            let text = if composing { c"ㅎ" } else { c"" };
            entry_preedit(entry, text.as_ptr(), null_mut());
            gtk_widget_queue_draw(entry);
            let pixel = paint(window, offscreen, "placeholder");
            assert_eq!(gtk_widget_has_focus(entry), 1);
            let drawn = (256..380).any(|x| (90..110).any(|y| pixel(x, y) != FILL));
            assert_eq!(drawn, !composing);
        }
        entry_preedit(entry, c"".as_ptr(), null_mut());
        focus(entry, false);

        // The ring of a switch follows its track.
        let switch = with_host(window, |host| {
            let index = host.ui.items.iter().position(|item| item.action == "s");
            host.widgets[index.unwrap()]
        });
        let track = |stage: &str| {
            let pixel = paint(window, offscreen, stage);
            let rows = |x| (15..55).filter(|&y| pixel(x, y) == MARK).count();
            (602..658).map(rows).max().unwrap()
        };
        let usual = track("switch");
        // GTK_STATE_FLAG_FOCUSED
        gtk_widget_set_state_flags(switch, 32, 0);
        assert_eq!(track("focused switch") + 4, usual);
        gtk_widget_set_state_flags(switch, 0, 1);

        point(window, Some((190, 40)));
        let pixel = paint(window, offscreen, "hover");
        assert_eq!([pixel(60, 40), pixel(195, 45)], [HOVER; 2]);
        let card = with_host(window, |host| host.widgets[1]);
        // GTK_STATE_FLAG_ACTIVE
        gtk_widget_set_state_flags(card, 1, 0);
        point(window, Some((60, 40)));
        let pixel = paint(window, offscreen, "press");
        assert_eq!([pixel(60, 40), pixel(195, 45)], [PRESS, FILL]);
        gtk_widget_set_state_flags(card, 0, 1);
        point(window, None);
        let pixel = paint(window, offscreen, "left");
        assert_eq!(pixel(60, 40), FILL);

        // The list lies over the end of the area, at its current choice.
        with_host(window, |host| {
            open.set(true);
            host.render();
            assert_eq!(host.ui.scrolls[1].key, "p:list");
        });
        let pixel = paint(window, offscreen, "list");
        assert_eq!(pixel(44, 440), FILL);
        with_host(window, |host| {
            let chosen = |item: &Item| item.action == "p:pick:30";
            let chosen = host.ui.items.iter().position(chosen).unwrap();
            let shown = host.ui.visible_rect(chosen).expect("in view");
            assert_eq!(shown[3], 28);
            // Another width of the window closes it.
            width.set(780);
            host.render();
            assert!(!open.get() && host.ui.popups.is_empty());
        });
        gtk_widget_destroy(offscreen);
        gtk_widget_destroy(window);
    }
}
