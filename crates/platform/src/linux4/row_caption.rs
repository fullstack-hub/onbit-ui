//! A fixed text decoration already described by a RowList button.
//! Let GTK announce the row once, and snapshot each caption in place.
use super::*;
use gtk::{gsk, pango, subclass::prelude::*};

// Only fold plain captions into a button whose name contains the complete
// text of every column, in reading order. The name can also include position and selection.
pub(super) fn decorations(layout: &crate::row_slots::Layout<'_>) -> Vec<bool> {
    let ui = layout.ui;
    let mut described = vec![false; ui.items.len()];
    for (area, width) in ui.scrolls.iter().zip(&layout.widths) {
        let Some(width) = *width else {
            continue;
        };
        for first in area.items.clone().step_by(width) {
            let mut name = ui.accessible_name(first);
            let labels =
                (first + 1..first + width).filter(|&i| matches!(ui.items[i].kind, Kind::Text(_)));
            if labels.clone().all(|i| {
                let item = &ui.items[i];
                if item.centered
                    || item.text.is_empty()
                    || item.text.trim() != item.text
                    || ui.control_tooltip(i).is_some()
                {
                    return false;
                }
                let Some(rest) = name.strip_prefix(&item.text) else {
                    return false;
                };
                if !rest.is_empty() && !rest.starts_with([',', ' ']) {
                    return false;
                }
                name = rest.trim_start_matches([',', ' ']);
                true
            }) {
                for i in labels {
                    described[i] = true;
                }
            }
        }
    }
    described
}
mod imp {
    use super::*;
    #[derive(Default)]
    pub struct Caption {
        pub(super) text: RefCell<String>,
        pub(super) cache: RefCell<Option<Cell>>,
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Caption {
        const NAME: &'static str = "OnbitRowCaption";
        type Type = super::Caption;
        type ParentType = gtk::Widget;
        fn class_init(class: &mut Self::Class) {
            class.set_css_name("inscription");
            class.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }
    impl ObjectImpl for Caption {
        fn constructed(&self) {
            self.parent_constructed();
            // Create the context before attachment, like GtkInscription.
            // GTK then applies the CSS font change when the cell is rooted.
            self.obj().pango_context();
            self.obj().set_can_target(false);
        }
    }
    impl WidgetImpl for Caption {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let w = self.obj();
            let text = self.text.borrow();
            let mut cache = self.cache.borrow_mut();
            if let Some(node) = update(&w, &text, &mut cache) {
                snapshot.append_node(&node);
                return;
            }
            let layout = w.create_pango_layout(Some(&text));
            layout.set_width(w.width() * pango::SCALE);
            layout.set_height(w.height() * pango::SCALE);
            layout.set_wrap(pango::WrapMode::WordChar);
            layout.set_ellipsize(pango::EllipsizeMode::End);
            if w.direction() == gtk::TextDirection::Rtl {
                layout.set_alignment(pango::Alignment::Right);
            }
            let y = if w.allocated_baseline() >= 0 {
                w.allocated_baseline() - layout.baseline() / pango::SCALE
            } else if layout.is_ellipsized() {
                0
            } else {
                (w.height() - layout.pixel_size().1).max(0) / 2
            };
            let native = gtk::Snapshot::new();
            native.push_clip(&gtk::graphene::Rect::new(
                0.,
                0.,
                w.width() as f32,
                w.height() as f32,
            ));
            native.render_layout(&w.style_context(), 0., y as f64, &layout);
            native.pop();
            *cache = None;
            if let Some(n) = native.to_node() {
                if !layout.is_ellipsized() {
                    *cache = capture(&w, &text, &n);
                }
                snapshot.append_node(&n);
            }
        }
    }
}
glib::wrapper! {
    pub struct Caption(ObjectSubclass<imp::Caption>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}
impl Caption {
    pub(super) fn set(&self, text: &str) {
        text.clone_into(&mut self.imp().text.borrow_mut());
        self.queue_draw();
    }
}
// Reuse a single unclipped Pango run only for fixed-width digits.
// New words, ligatures, font changes and different bounds reshape normally.
struct Cell {
    before: String,
    after: String,
    digits: [u32; 10],
    range: std::ops::Range<usize>,
    font: gtk::pango::Font,
    glyphs: gtk::pango::GlyphString,
    color: gdk::RGBA,
    offset: gtk::graphene::Point,
    transform: Option<gsk::Transform>,
    size: (i32, i32, i32),
    serial: u32,
}
fn update(w: &Caption, text: &str, cache: &mut Option<Cell>) -> Option<gsk::RenderNode> {
    let size = (w.width(), w.height(), w.allocated_baseline());
    if let Some(c) = cache
        && text.len() == c.range.end + c.after.len()
        && text.starts_with(&c.before)
        && text.ends_with(&c.after)
        && text.as_bytes()[c.range.clone()]
            .iter()
            .all(u8::is_ascii_digit)
        && c.size == size
        && w.direction() == gtk::TextDirection::Ltr
        && w.pango_context().serial() == c.serial
        && w.style_context().color() == c.color
    {
        for i in c.range.clone() {
            c.glyphs.glyph_info_mut()[i]
                .set_glyph(c.digits[usize::from(text.as_bytes()[i] - b'0')]);
        }
        let n = gsk::TextNode::new(&c.font, &c.glyphs, &c.color, &c.offset)?;
        return Some(match c.transform.as_ref() {
            Some(t) => gsk::TransformNode::new(n, t).upcast(),
            None => n.upcast(),
        });
    }
    None
}
fn capture(w: &Caption, text: &str, native: &gsk::RenderNode) -> Option<Cell> {
    if !text.is_ascii() || text.len() > 128 || w.direction() != gtk::TextDirection::Ltr {
        return None;
    }
    let start = text.find(|ch: char| ch.is_ascii_digit())?;
    let end = text.len()
        - text[start..]
            .trim_start_matches(|ch: char| ch.is_ascii_digit())
            .len();
    if (start != 0 && !text[..start].ends_with(' '))
        || (end < text.len() && !text[end..].starts_with(' '))
    {
        return None;
    }
    let (sub, transform) = match native.downcast_ref::<gsk::TransformNode>() {
        Some(t) => (t.child(), Some(t.transform())),
        None => (native.clone(), None),
    };
    let t = sub.downcast_ref::<gsk::TextNode>()?;
    if t.num_glyphs() as usize != text.len() {
        return None;
    }
    let l = w.create_pango_layout(Some("0123456789"));
    let run = l.line_readonly(0)?.runs().into_iter().next()?;
    let font = t.font();
    let numbers = run.glyph_string();
    if numbers.num_glyphs() != 10 || run.item().analysis().font() != font {
        return None;
    }
    let digit = numbers.glyph_info();
    let digits = std::array::from_fn(|i| digit[i].glyph());
    let width = digit[0].geometry().width();
    if !digit.iter().all(|g| {
        g.geometry().width() == width
            && g.geometry().x_offset() == 0
            && g.geometry().y_offset() == 0
    }) {
        return None;
    }
    let mut glyphs = pango::GlyphString::new();
    glyphs.set_size(t.num_glyphs() as i32);
    glyphs.glyph_info_mut().clone_from_slice(&t.glyphs());
    for i in start..end {
        let glyph = &glyphs.glyph_info()[i];
        if glyph.glyph() != digits[usize::from(text.as_bytes()[i] - b'0')]
            || glyph.geometry().width() != width
            || glyph.geometry().x_offset() != 0
            || glyph.geometry().y_offset() != 0
        {
            return None;
        }
    }
    Some(Cell {
        before: text[..start].into(),
        after: text[end..].into(),
        range: start..end,
        digits,
        font,
        glyphs,
        color: t.color(),
        offset: t.offset(),
        transform,
        size: (w.width(), w.height(), w.allocated_baseline()),
        serial: w.pango_context().serial(),
    })
}

// A row can be rebound many times during one fling. Give its native
// button a live name source and batch the final announcements at rest.
// AT-SPI queries follow LabelledBy even while the list is moving.
#[derive(Default)]
pub(super) struct Names {
    labels: std::collections::HashMap<gtk::Widget, (gtk::Label, String)>,
    timer: Option<glib::SourceId>,
}
impl Names {
    pub(super) fn active(&self) -> bool {
        !self.labels.is_empty()
    }
    pub(super) fn restore(&mut self, button: &gtk::Widget) {
        if let Some((_source, name)) = self.labels.remove(button) {
            Self::apply(button, &name);
        }
    }
    fn apply(button: &gtk::Widget, name: &str) {
        button.update_property(&[gtk::accessible::Property::Label(name)]);
        button.reset_relation(gtk::AccessibleRelation::LabelledBy);
    }
    pub(super) fn rename(&mut self, button: &gtk::Widget, name: &str) {
        use std::collections::hash_map::Entry;
        match self.labels.entry(button.clone()) {
            Entry::Vacant(entry) => {
                let source = gtk::Label::new(Some(name));
                button.update_relation(&[gtk::accessible::Relation::LabelledBy(&[
                    source.upcast_ref()
                ])]);
                entry.insert((source, name.to_owned()));
            }
            Entry::Occupied(mut entry) => {
                let (source, text) = entry.get_mut();
                source.update_property(&[gtk::accessible::Property::Label(name)]);
                name.clone_into(text);
            }
        }
    }
    pub(super) fn schedule(&mut self, id: WindowId) {
        if self.labels.is_empty() {
            return;
        }
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        self.timer = Some(glib::timeout_add_local_once(
            Duration::from_millis(100),
            move || {
                with(id, |h| {
                    h.names.timer = None;
                    h.names.flush();
                });
            },
        ));
    }
    pub(super) fn flush(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        for (button, (_source, name)) in self.labels.drain() {
            Self::apply(&button, &name);
        }
    }
}
impl Drop for Names {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
    }
}
