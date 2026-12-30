//! Keep the pixels of visible RowList items. GTK owns the buttons, text,
//! focus and scrolling. A moving viewport transform normally damages the
//! whole list, including the space between columns. Give Cairo a stationary
//! image for each occupied strip of a row. Keep only visible rows.
use super::*;
use gtk::{cairo, graphene::Rect, gsk, subclass::prelude::*};
use std::collections::HashMap;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Canvas {
        pub(super) frames: RefCell<HashMap<gtk::Widget, Frame>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Canvas {
        const NAME: &'static str = "OnbitRowCanvas";
        type Type = super::Canvas;
        type ParentType = gtk::Fixed;
    }
    impl ObjectImpl for Canvas {}
    impl FixedImpl for Canvas {}
    impl WidgetImpl for Canvas {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let canvas = self.obj();
            let mut previous = self.frames.take();
            let cairo = canvas
                .native()
                .and_then(|n| n.renderer())
                .is_some_and(|r| r.is::<gsk::CairoRenderer>());
            let x11 = WidgetExt::display(&*canvas).type_().name() == "GdkX11Display";
            if !cairo && !x11 {
                return self.parent_snapshot(snapshot);
            }
            // On X11 Cairo can draw the projected glyphs directly. Creating
            // and blending intermediate textures costs more than it saves.
            let rasterize = !x11;
            let mut frames = HashMap::new();
            let mut child = canvas.first_child();
            while let Some(w) = child {
                child = w.next_sibling();
                let Some(document) = document(&w) else {
                    canvas.snapshot_child(&w, snapshot);
                    continue;
                };
                let native = gtk::Snapshot::new();
                canvas.snapshot_child(&w, &native);
                let Some(node) = native.to_node() else {
                    continue;
                };
                let mut frame = None;
                let replacement =
                    replace_viewport(&node, &document, 0, &mut |clip, offset, group| {
                        let (pixels, result) = Frame::render(
                            clip,
                            offset,
                            group,
                            canvas.scale_factor(),
                            rasterize,
                            previous.remove(&w),
                        )?;
                        if rasterize {
                            frame = Some(pixels);
                        }
                        Some(result)
                    });
                if let Some(frame) = frame {
                    frames.insert(w, frame);
                }
                snapshot.append_node(replacement.as_ref().unwrap_or(&node));
            }
            self.frames.replace(frames);
        }
    }
}

glib::wrapper! {
    pub struct Canvas(ObjectSubclass<imp::Canvas>)
        @extends gtk::Widget, gtk::Fixed,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

pub(super) fn new() -> gtk::Fixed {
    glib::Object::new::<Canvas>().upcast()
}

// Only grouped rows have a GtkFixed inside the document. Snapshotting the
// viewport's child yields GTK's cached node. Match that exact node below so
// a theme's extra clips, shadows and the scrollbars stay native.
fn document(view: &gtk::Widget) -> Option<gsk::RenderNode> {
    let viewport = view
        .downcast_ref::<gtk::ScrolledWindow>()?
        .child()?
        .downcast::<gtk::Viewport>()
        .ok()?;
    let content = viewport.child()?.downcast::<gtk::Fixed>().ok()?;
    if !content.first_child()?.is::<gtk::Fixed>() {
        return None;
    }
    let snapshot = gtk::Snapshot::new();
    viewport.snapshot_child(&content, &snapshot);
    let node = snapshot.to_node()?;
    Some(match node.downcast_ref::<gsk::TransformNode>() {
        Some(t) => t.child(),
        None => node,
    })
}

fn translation(t: &gsk::TransformNode) -> Option<(i32, i32)> {
    let transform = t.transform();
    if transform.category() != gsk::TransformCategory::_2dTranslate {
        return None;
    }
    let (x, y) = transform.to_translate();
    (x.fract() == 0. && y.fract() == 0.).then_some((x as i32, y as i32))
}

// The standard path is the window offset, the scroller's children, then
// the viewport clip. Any other composition can use the original GTK node.
fn replace_viewport(
    node: &gsk::RenderNode,
    document: &gsk::RenderNode,
    depth: u8,
    render: &mut impl FnMut(Rect, (i32, i32), &gsk::ContainerNode) -> Option<gsk::RenderNode>,
) -> Option<gsk::RenderNode> {
    if let Some(clip) = node.downcast_ref::<gsk::ClipNode>() {
        let child = clip.child();
        let offset = if child.as_ptr() == document.as_ptr() {
            (0, 0)
        } else {
            let movement = child.downcast_ref::<gsk::TransformNode>()?;
            if movement.child().as_ptr() != document.as_ptr() {
                return None;
            }
            translation(movement)?
        };
        return render(clip.clip(), offset, document.downcast_ref()?);
    }
    if depth >= 2 {
        return None;
    }
    if let Some(t) = node.downcast_ref::<gsk::TransformNode>() {
        translation(t)?;
        let child = replace_viewport(&t.child(), document, depth + 1, render)?;
        return Some(gsk::TransformNode::new(child, &t.transform()).upcast());
    }
    let group = node.downcast_ref::<gsk::ContainerNode>()?;
    let mut children: Vec<_> = (0..group.n_children()).map(|i| group.child(i)).collect();
    for child in &mut children {
        if let Some(new) = replace_viewport(child, document, depth + 1, render) {
            *child = new;
            return Some(gsk::ContainerNode::new(&children).upcast());
        }
    }
    None
}

// A row may have a large gap between the text and a right-aligned
// value. Keep its occupied strips together in a single small allocation.
#[cfg_attr(test, derive(Clone))]
struct Row {
    node: gsk::RenderNode,
    strips: Vec<(Rect, gdk::MemoryTexture)>,
    bytes: usize,
}

#[cfg_attr(test, derive(Clone))]
struct Frame {
    scale: i32,
    rows: Vec<Row>,
    #[cfg(test)]
    repainted: usize,
    #[cfg(test)]
    visible: usize,
}

impl Row {
    fn new(node: &gsk::RenderNode, scale: i32, available: usize) -> Option<Self> {
        let bounds = node.bounds();
        // Include one extra logical pixel around hinted text at high scale.
        let start = bounds.x().floor() - 1.;
        let end = (bounds.x() + bounds.width()).ceil() + 1.;
        let top = bounds.y().floor() - 1.;
        let height = (bounds.y() + bounds.height()).ceil() + 1. - top;
        let mid = (start + end) * 0.5;
        let mut left = start;
        let mut right = end;
        let group = node.downcast_ref::<gsk::ContainerNode>()?;
        let parts = (0..group.n_children())
            .map(|i| group.child(i))
            .collect::<Vec<_>>();
        for child in &parts {
            let r = child.bounds();
            if r.x() >= mid {
                right = right.min(r.x().floor() - 1.);
            } else if r.x() + r.width() <= mid {
                left = left.max((r.x() + r.width()).ceil() + 1.);
            } else {
                left = end;
                right = end;
                break;
            }
        }
        if left >= right {
            left = end;
            right = end;
        }
        let gap = right - left;
        let w = (end - start - gap) * scale as f32;
        let h = height * scale as f32;
        if !(w >= 1. && h >= 1. && w * h * 4. <= available as f32) {
            return None;
        }
        let image = cairo::ImageSurface::create(cairo::Format::ARgb32, w as i32, h as i32).ok()?;
        image.set_device_scale(scale.into(), scale.into());
        let cr = cairo::Context::new(&image).ok()?;
        for part in parts {
            cr.identity_matrix();
            cr.translate(
                -(start + if part.bounds().x() >= right { gap } else { 0. }) as f64,
                -top as f64,
            );
            part.draw(&cr);
        }
        cr.status().ok()?;
        drop(cr);
        let stride = image.stride() as usize;
        let data = glib::Bytes::from_owned(image.take_data().ok()?);
        let format = if cfg!(target_endian = "little") {
            gdk::MemoryFormat::B8g8r8a8Premultiplied
        } else {
            gdk::MemoryFormat::A8r8g8b8Premultiplied
        };
        let mut offset = 0;
        let mut strips = Vec::new();
        for (x, stop) in [(start, left), (right, end)] {
            if x >= stop {
                continue;
            }
            let pixels = glib::Bytes::from_bytes(&data, offset..);
            let width = (stop - x) as i32 * scale;
            let texture = gdk::MemoryTexture::new(width, h as i32, format, &pixels, stride);
            strips.push((Rect::new(x, top, stop - x, height), texture));
            offset += width as usize * 4;
        }
        Some(Self {
            node: node.clone(),
            strips,
            bytes: data.len(),
        })
    }
}

// GTK can abandon fine-grained damage when a scroll changes many text
// rectangles. Draw an aligned column in one Pango call. Only move trailing
// text past other rows if the row bounds are disjoint. Keep the original
// nodes for mixed fonts, clipping, overlaps and other transforms.
fn text_columns(rows: &[gsk::RenderNode]) -> Option<gsk::ContainerNode> {
    use gtk::{graphene::Point, pango};
    struct Column {
        font: pango::Font,
        color: gdk::RGBA,
        origin: Point,
        glyphs: pango::GlyphString,
    }
    let mut columns = Vec::<Column>::new();
    let mut output = Vec::new();
    let mut bottom = f32::NEG_INFINITY;
    for (index, row) in rows.iter().enumerate() {
        let rect = row.bounds();
        if rect.y() < bottom {
            return None;
        }
        bottom = rect.y() + rect.height();
        let outer = row.downcast_ref::<gsk::TransformNode>()?;
        let (x, y) = translation(outer)?;
        let group = outer.child().downcast::<gsk::ContainerNode>().ok()?;
        let mut n = group.n_children();
        let mut count = 0;
        while n > 0 {
            let child = group.child(n - 1);
            let Some(inner) = child.downcast_ref::<gsk::TransformNode>() else {
                break;
            };
            let Ok(text) = inner.child().downcast::<gsk::TextNode>() else {
                break;
            };
            let (dx, dy) = translation(inner)?;
            let pt = text.offset();
            let x = x.checked_add(dx)? as f32 + pt.x();
            let y = y.checked_add(dy)? as f32 + pt.y();
            if index == 0 {
                columns.push(Column {
                    font: text.font(),
                    color: text.color(),
                    origin: Point::new(x, y),
                    glyphs: pango::GlyphString::new(),
                });
            }
            let col = columns.get_mut(count)?;
            let offset = y - col.origin.y();
            if col.font != text.font()
                || col.color != text.color()
                || x != col.origin.x()
                || !offset.is_finite()
                || offset.fract() != 0.
                || offset.abs() > 32767.
                || text.has_color_glyphs()
            {
                return None;
            }
            let offset = offset as i32 * pango::SCALE;
            let first = col.glyphs.num_glyphs();
            col.glyphs
                .set_size(first.checked_add(text.num_glyphs().try_into().ok()?)?);
            let added = &mut col.glyphs.glyph_info_mut()[first as usize..];
            added.clone_from_slice(&text.glyphs());
            // Position each glyph relative to the column origin, not the
            // preceding line's final pen position.
            let mut pen = 0i32;
            for glyph in added {
                let geom = glyph.geometry_mut();
                geom.set_y_offset(geom.y_offset().checked_add(offset)?);
                geom.set_x_offset(geom.x_offset().checked_add(pen)?);
                pen = pen.checked_add(geom.width())?;
                geom.set_width(0);
            }
            count += 1;
            n -= 1;
        }
        if count == 0 || count != columns.len() {
            return None;
        }
        for i in 0..n {
            output.push(gsk::TransformNode::new(group.child(i), &outer.transform()).upcast());
        }
    }
    for col in columns.iter().rev() {
        output.push(gsk::TextNode::new(&col.font, &col.glyphs, &col.color, &col.origin)?.upcast());
    }
    Some(gsk::ContainerNode::new(&output))
}

impl Frame {
    fn render(
        clip: Rect,
        (dx, dy): (i32, i32),
        group: &gsk::ContainerNode,
        scale: i32,
        rasterize: bool,
        previous: Option<Self>,
    ) -> Option<(Self, gsk::RenderNode)> {
        let mut old = previous
            .filter(|p| p.scale == scale)
            .map(|p| p.rows)
            .unwrap_or_default();
        let mut rows = Vec::new();
        let mut output = Vec::new();
        // One generation of visible rows, with a hard ceiling on large displays.
        let mut available = 4 * 1024 * 1024;
        #[cfg(test)]
        let mut repainted = 0;
        for i in 0..group.n_children() {
            let child = group.child(i);
            let r = child.bounds();
            let top = r.y() + dy as f32;
            if top >= clip.y() + clip.height() || top + r.height() <= clip.y() {
                continue;
            }
            let (x, y, node) = if let Some(t) = child.downcast_ref::<gsk::TransformNode>() {
                let (x, y) = translation(t)?;
                (x.checked_add(dx)?, y.checked_add(dy)?, t.child())
            } else {
                (dx, dy, child)
            };
            // Keep the native glyph nodes. Translate each visible
            // row into viewport coordinates so an offset change does not
            // invalidate the full document, including its overscan.
            if !rasterize {
                let transform =
                    gsk::Transform::new().translate(&gtk::graphene::Point::new(x as f32, y as f32));
                output.push(gsk::TransformNode::new(node, &transform).upcast());
                continue;
            }
            // A style, text, icon or selection change replaces the cached
            // GTK node. A pure translation leaves the same immutable node.
            let row = if let Some(slot) = old.iter().position(|r| r.node.as_ptr() == node.as_ptr())
            {
                old.swap_remove(slot)
            } else {
                #[cfg(test)]
                {
                    repainted += 1;
                }
                Row::new(&node, scale, available)?
            };
            available = available.checked_sub(row.bytes)?;
            for (bounds, image) in &row.strips {
                let rect = Rect::new(
                    x as f32 + bounds.x(),
                    y as f32 + bounds.y(),
                    bounds.width(),
                    bounds.height(),
                );
                output.push(gsk::TextureNode::new(image, &rect).upcast());
            }
            rows.push(row);
        }
        if output.is_empty() {
            return None;
        }
        let group = if !rasterize && output.len() > 1 {
            text_columns(&output)
        } else {
            None
        }
        .unwrap_or_else(|| gsk::ContainerNode::new(&output));
        let content = if clip.contains_rect(&group.bounds()) {
            group.upcast()
        } else {
            gsk::ClipNode::new(group, &clip).upcast()
        };
        Some((
            Self {
                scale,
                rows,
                #[cfg(test)]
                repainted,
                #[cfg(test)]
                visible: output.len(),
            },
            content,
        ))
    }
}

#[cfg(test)]
pub(super) fn check(canvas: &gtk::Fixed, view: &gtk::ScrolledWindow, expected: usize) {
    let parent = canvas.parent().unwrap();
    let s = gtk::Snapshot::new();
    parent.snapshot_child(canvas, &s);
    let c = canvas.downcast_ref::<Canvas>().unwrap();
    let frames = c.imp().frames.borrow();
    let x11 = WidgetExt::display(canvas).type_().name() == "GdkX11Display";
    let frame = frames.get(view.upcast_ref::<gtk::Widget>());
    assert_eq!(frame.is_none(), x11);
    if let Some(frame) = frame {
        assert_eq!(frame.repainted, expected);
        assert_eq!(frame.rows.len(), 12);
        assert!(
            frame.rows.iter().map(|row| row.bytes).sum::<usize>()
                < 800 * 576 * 4 * canvas.scale_factor().pow(2) as usize / 2
        );
    }
    let native = gtk::Snapshot::new();
    canvas.snapshot_child(view, &native);
    let scene = native.to_node().unwrap();
    let doc = document(view.upcast_ref()).unwrap();
    let mut rebuilt = None;
    let changed = replace_viewport(&scene, &doc, 0, &mut |clip, offset, group| {
        let (f, output) = Frame::render(
            clip,
            offset,
            group,
            canvas.scale_factor(),
            true,
            frame.cloned(),
        )?;
        rebuilt = Some(f);
        Some(output)
    })
    .unwrap();
    assert_eq!(rebuilt.unwrap().repainted, if x11 { 12 } else { 0 });
    let pixels = |node: &gsk::RenderNode| {
        let scale = canvas.scale_factor();
        let surface =
            cairo::ImageSurface::create(cairo::Format::ARgb32, 800 * scale, 600 * scale).unwrap();
        surface.set_device_scale(scale.into(), scale.into());
        let cr = cairo::Context::new(&surface).unwrap();
        cr.set_source_rgb(0.92, 0.96, 0.97);
        cr.paint().unwrap();
        node.draw(&cr);
        drop(cr);
        surface.take_data().unwrap()
    };
    let original = pixels(&scene);
    assert!(original.as_ref() == pixels(&changed).as_ref());
    let projected = replace_viewport(&scene, &doc, 0, &mut |clip, offset, group| {
        let (cache, output) =
            Frame::render(clip, offset, group, canvas.scale_factor(), false, None)?;
        assert!(cache.rows.is_empty());
        assert_eq!(cache.repainted, 0);
        assert_eq!(cache.visible, 12);
        assert!(group.n_children() as usize > cache.visible);
        Some(output)
    })
    .unwrap();
    assert!(original.as_ref() == pixels(&projected).as_ref());
}
