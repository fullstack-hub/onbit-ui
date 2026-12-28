//! Configurable primitives and platform actions. Sizes are in logical pixels.
use crate::{
    layout::{Control, Layout},
    media::Raster,
    services,
    widgets::{Canvas, Line, Rect},
    *,
};

macro_rules! options {
    ($name:ident { $( $field:ident : $ty:ty = $default:expr ),+ $(,)? }) => {
        #[derive(Clone, Debug)]
        #[must_use]
        pub struct $name { $( $field:$ty ),+ }
        impl Default for $name {
            fn default()->Self { Self { $( $field:$default ),+ } }
        }
        impl $name {
            pub fn new()->Self {Self::default()}
            $(pub fn $field(mut self,value:$ty)->Self{self.$field=value; self})+
        }
    }
}
options!(Checkbox {
    checked: bool = false,
    mixed: bool = false,
    height: i32 = 40,
    width: i32 = 220
});
impl Checkbox {
    pub fn show<'a>(self, col: &'a mut Layout<'_>, label: &str) -> Control<'a> {
        col.checkbox_sized(label, self.checked, self.width, self.height)
            .mixed(self.mixed)
    }
}
macro_rules! input {
    ($name:ident,$secret:expr) => {
        options!($name {
            show_label: bool = true,
            height: i32 = 40,
            width: i32 = 220,
            enabled: bool = true
        });
        impl $name {
            pub fn show<'a>(
                self,
                col: &'a mut Layout<'_>,
                label: &str,
                placeholder: &str,
                key: &str,
            ) -> Control<'a> {
                if self.show_label && !label.is_empty() {
                    col.heading(label);
                }
                let field = col.field_sized(placeholder, key, self.width, self.height);
                let field = field.enabled(self.enabled);
                if $secret { field.secret() } else { field }
            }
        }
    };
}
input!(TextInput, false);
input!(PasswordInput, true);
options!(Progress {
    maximum: f64 = 100.,
    show_label: bool = true,
    height: i32 = 24,
    indeterminate: bool = false,
    accessibility_label: String = String::new()
});
impl Progress {
    pub fn show(self, col: &mut Layout<'_>, label: &str, value: f64) {
        let progress = if self.maximum.is_finite() && self.maximum > 0. && value.is_finite() {
            (value / self.maximum).clamp(0., 1.)
        } else {
            0.
        };
        if self.show_label {
            if self.indeterminate {
                col.heading(label);
            } else {
                col.heading(&format!("{label} {:.0}%", progress * 100.));
            }
        }
        col.slot(220, self.height.max(1), |ui, r| {
            ui.progress_label(self.accessibility_label, |ui| {
                if self.indeterminate {
                    ui.indeterminate_progress(r);
                } else {
                    ui.progress(r, progress);
                }
            });
        });
    }
}
options!(Symbol {
    size: i32 = 24,
    style: Style = Style::Accent
});
impl Symbol {
    pub fn show(self, ui: &mut Ui, [x, y, w, h]: Rect, icon: impl IconSource) {
        let size = self.size.min(w).min(h);
        if size > 0 {
            ui.icon(
                [x + (w - size) / 2, y + (h - size) / 2, size, size],
                icon,
                self.style,
            );
        }
    }
}
options!(Typography {
    style: Style = Style::Body,
    centered: bool = false
});
impl Typography {
    pub fn show(self, ui: &mut Ui, r: Rect, text: &str) {
        if self.centered {
            ui.centered_text(r, text, self.style)
        } else {
            ui.text(r, text, self.style)
        }
    }
}
options!(CodeBlock {
    rust: bool = false,
    line_numbers: bool = true,
    first_line: usize = 1,
    diff_marks: bool = true
});
impl CodeBlock {
    pub fn show(self, ui: &mut Ui, r: Rect, lines: &[(Line, &str)]) {
        let start = ui.items.len();
        ui.code_lines_with(
            r,
            lines,
            self.line_numbers.then_some(self.first_line),
            self.diff_marks,
        );
        if self.rust {
            let lines = lines.iter().enumerate().map(|(i, (_, s))| (i + 1, *s));
            code::highlight(&mut ui.items[start..], lines, 0);
        }
    }
}
options!(DescriptionList {
    label_percent: u8 = 33,
    dividers: bool = true,
    label_style: Style = Style::Muted
});
impl DescriptionList {
    pub fn show(self, ui: &mut Ui, [x, y, w, h]: Rect, rows: &[(&str, &str)]) {
        let stride = h / (rows.len().max(1) as i32);
        if stride < 1 || w < 2 {
            return;
        }
        let split = (w.saturating_mul(i32::from(self.label_percent)) / 100).clamp(1, w - 1);
        for (i, (k, v)) in rows.iter().enumerate() {
            let top = y + i as i32 * stride;
            ui.text([x, top, split, stride], *k, self.label_style);
            ui.text([x + split, top, w - split, stride], *v, Style::Body);
            if self.dividers {
                ui.separator([x, top + stride - 1, w, 1]);
            }
        }
    }
}
options!(Separator {
    inset: i32 = 0,
    fill: Fill = Fill::Line,
    vertical: bool = false
});
impl Separator {
    pub fn show(self, ui: &mut Ui, mut r: Rect) {
        let axis = usize::from(self.vertical);
        let d = self.inset.max(0);
        if d >= r[axis + 2].div_euclid(2) + r[axis + 2].rem_euclid(2) {
            return;
        }
        r[axis] += d;
        r[axis + 2] -= 2 * d;
        ui.panel(r, self.fill, 0);
    }
}
options!(StatusBar {
    background: Fill = Fill::Sidebar,
    show_detail: bool = true,
    padding: i32 = 10
});
impl StatusBar {
    pub fn show(self, ui: &mut Ui, [x, y, w, h]: Rect, message: &str, detail: &str) {
        if w <= 0 || h <= 0 {
            return;
        }
        let pad = self.padding.clamp(0, w / 4);
        let split = if self.show_detail { w * 2 / 3 } else { w - pad };
        ui.panel([x, y, w, h], self.background, 0);
        ui.text([x + pad, y, split - pad, h], message, Style::Body);
        if self.show_detail {
            ui.text([x + split, y, w - split - pad, h], detail, Style::Muted)
        }
    }
}
options!(Image {
    inset: i32 = 0,
    upscale: bool = true
});
impl Image {
    pub fn show(self, ui: &mut Ui, [x, y, w, h]: Rect, image: &Raster) {
        let pad = self.inset.max(0);
        if pad.saturating_mul(2) >= w.min(h) {
            return;
        }
        let (iw, ih) = image.dimensions();
        let (mut a, mut b) = (w - 2 * pad, h - 2 * pad);
        if !self.upscale {
            a = a.min(iw as i32);
            b = b.min(ih as i32);
        }
        ui.raster_image([x + (w - a) / 2, y + (h - b) / 2, a, b], image)
    }
}
options!(NativeSurface {
    inset: i32 = 0,
    cursor: Option<Cursor> = None,
    role: SurfaceRole = SurfaceRole::Group,
    // Screen readers ignore the surface while this is empty.
    label: String = String::new(),
    value: String = String::new(),
    // Takes the keyboard when pressed or named by a focus request.
    focusable: bool = false
});
options!(CursorArea {
    cursor: Cursor = Cursor::Pointer
});
impl CursorArea {
    /// Show the shape over this rectangle. See [`Ui::cursor`].
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.cursor(rect, self.cursor)
    }
}
impl NativeSurface {
    /// Reserve the area for [`Application::native_surface`]. See [`Ui::native_surface`].
    pub fn show(self, ui: &mut Ui, [x, y, w, h]: Rect, name: &str) {
        let pad = self.inset.max(0);
        let side = |n: i32| n.saturating_sub(pad.saturating_mul(2)).max(0);
        let rect = [x + pad, y + pad, side(w), side(h)];
        ui.native_surface(rect, name);
        if self.focusable {
            ui.focusable_surface(name);
        }
        if !self.label.is_empty() {
            ui.surface_accessibility(name, self.role, self.label, self.value);
        }
        if let Some(cursor) = self.cursor {
            ui.cursor(rect, cursor);
        }
    }
}
options!(ScrollArea {
    axes: ScrollAxes = ScrollAxes::Vertical,
    // Windows draws bars of 17 units, macOS of 15 when they are always shown.
    gutter: i32 = 18
});
impl ScrollArea {
    /// Clip `children` to `rect` and scroll them over `content`, a width and a
    /// height. The closure receives the rectangle to place items in. An area
    /// that scrolls in one direction keeps `gutter` clear beside its bar,
    /// because bars take up space on some systems. See [`Ui::scroll_area`].
    pub fn show(
        self,
        ui: &mut Ui,
        rect: Rect,
        key: &str,
        content: [i32; 2],
        children: impl FnOnce(&mut Ui, Rect),
    ) {
        let gutter = self.gutter.max(0);
        ui.scroll_area(rect, key, self.axes, content, |ui, [x, y, w, h]| {
            let clear = |size: i32, bar: bool| if bar { (size - gutter).max(0) } else { size };
            let w = clear(w, self.axes == ScrollAxes::Vertical);
            let h = clear(h, self.axes == ScrollAxes::Horizontal);
            children(ui, [x, y, w, h])
        })
    }
}
options!(Stroke {
    width: f32 = 1.,
    color: Fill = Fill::Plot,
    closed: bool = false
});
impl Stroke {
    pub fn show(self, ui: &mut Ui, r: Rect, points: &[[f32; 2]]) {
        if self.closed && points.len() > 2 && points.first() != points.last() {
            let mut path = points.to_vec();
            path.push(points[0]);
            Canvas::stroke(ui, r, &path, self.width, self.color);
        } else {
            Canvas::stroke(ui, r, points, self.width, self.color);
        }
    }
}
options!(Clipboard {
    allow_copy: bool = true,
    allow_paste: bool = true,
    primary_copy: bool = true
});
impl Clipboard {
    pub fn show(self, row: &mut Layout<'_>, key: &'static str, copy: &str, paste: &str) {
        if self.allow_copy {
            let btn = row.button(copy);
            let btn = if self.primary_copy {
                btn.primary()
            } else {
                btn
            };
            btn.on_click(move |s| {
                if s.interactive {
                    s.status = services::copy_text(s.get(key))
                        .map(|_| "Copied".to_owned())
                        .unwrap_or_else(|e| e);
                }
            });
        }
        if self.allow_paste {
            row.button(paste).on_click(move |s| {
                if s.interactive {
                    match services::paste_text() {
                        Ok(v) => s.set(key, v),
                        Err(e) => s.status = e,
                    }
                }
            });
        }
    }
}
impl Clipboard {
    /// Copy `image` and paste the clipboard's image. The same options apply as
    /// for [`Clipboard::show`].
    pub fn show_image(
        self,
        row: &mut Layout<'_>,
        image: &Raster,
        copy: &str,
        paste: &str,
        on_paste: impl Fn(&mut State, Raster) + 'static,
    ) {
        if self.allow_copy {
            let btn = row.button(copy);
            let btn = if self.primary_copy {
                btn.primary()
            } else {
                btn
            };
            let image = image.clone();
            btn.on_click(move |s| {
                if s.interactive {
                    s.status = services::copy_image(&image)
                        .map(|_| "Copied".to_owned())
                        .unwrap_or_else(|e| e);
                }
            });
        }
        if self.allow_paste {
            row.button(paste).on_click(move |s| {
                if s.interactive {
                    match services::paste_image() {
                        Ok(image) => on_paste(s, image),
                        Err(e) => s.status = e,
                    }
                }
            });
        }
    }
}
options!(PopupMenu {
    variant: Variant = Variant::Default,
    width: i32 = 220,
    height: i32 = 40,
    at: Option<[i32; 2]> = None
});
impl PopupMenu {
    pub fn show(
        self,
        col: &mut Layout<'_>,
        label: &str,
        entries: &'static [&'static str],
        on_select: impl Fn(&mut State, Option<usize>) + 'static,
    ) {
        col.button(label)
            .w(self.width)
            .h(self.height)
            .variant(self.variant)
            .on_click(move |s| {
                if s.interactive {
                    on_select(s, services::popup_menu(entries))
                }
            });
    }
    /// A button that opens `services::context_menu` with separators, checked
    /// and disabled entries, shortcut labels and submenus. The menu opens at
    /// the pointer, or at `.at` in window content coordinates.
    pub fn show_items(
        self,
        col: &mut Layout<'_>,
        label: &str,
        items: Vec<MenuItem>,
        on_select: impl Fn(&mut State, Option<String>) + 'static,
    ) {
        let at = self.at;
        col.button(label)
            .w(self.width)
            .h(self.height)
            .variant(self.variant)
            .on_click(move |s| {
                if s.interactive {
                    on_select(s, services::context_menu(&items, at))
                }
            });
    }
}
options!(FilePicker {variant:Variant=Variant::Default, width:i32=220, height:i32=40, extensions:&'static [&'static str]=&[]});
impl FilePicker {
    /// A button that asks the application for a dialog. In
    /// `Application::dispatch` read the request with `Action::get::<FileDialog>`
    /// and return it from `Application::take_file_dialog_request`.
    pub fn dialog(self, col: &mut Layout<'_>, label: &str, request: FileDialog) {
        col.button(label)
            .w(self.width)
            .h(self.height)
            .variant(self.variant)
            .action(Action::message(request).id(format!("file-dialog:{label}")));
    }
    /// The system dialog returns a path. The optional extension allowlist is checked before delivery.
    pub fn show(
        self,
        col: &mut Layout<'_>,
        label: &str,
        on_pick: impl Fn(&mut State, Result<Option<std::path::PathBuf>, String>) + 'static,
    ) {
        col.button(label)
            .w(self.width)
            .h(self.height)
            .variant(self.variant)
            .on_click(move |s| {
                if s.interactive {
                    let result = services::pick_file().and_then(|path| {
                        if !self.extensions.is_empty()
                            && let Some(p) = &path
                            && !p.extension().and_then(|v| v.to_str()).is_some_and(|ext| {
                                self.extensions.iter().any(|e| e.eq_ignore_ascii_case(ext))
                            })
                        {
                            return Err("Unsupported file type".into());
                        }
                        Ok(path)
                    });
                    on_pick(s, result);
                }
            });
    }
}

mod code;
