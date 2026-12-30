//! Put a demo's preview into the gallery window. This is the one place that
//! merges two [`Ui`] values.
use onbit_ui::*;

const ORIGIN: [i32; 2] = [302, 183];
const SIZE: [i32; 2] = [760, 248];

fn moved(mut rect: [i32; 4]) -> [i32; 4] {
    rect[0] += ORIGIN[0];
    rect[1] += ORIGIN[1];
    rect
}

pub(super) fn embed(ui: &mut Ui, preview: Ui, tree_generation: u64) {
    let base = ui.items.len();
    let (gestures, cursors) = (ui.gestures.len(), ui.cursors.len());
    let drags = ui.drag_regions.len();
    // Name every field, so that a new one does not get lost here.
    let Ui {
        slides,
        playback,
        // The window keeps its own appearance.
        variant: _,
        viewport: _,
        dark: _,
        theme: _,
        original_kinds,
        gestures: preview_gestures,
        action_labels,
        cursors: preview_cursors,
        cursor_images,
        // The preview does not take over drag regions.
        drag_regions: _,
        scrolls,
        tooltips,
        opacities,
        looks,
        shadows,
        blockers,
        selections,
        placeholders,
        // Set only while content is being added.
        picker: _,
        lists,
        #[cfg(target_os = "linux")]
        data_rows,
        // Filled for the whole window, after the render.
        placed: _,
        disabled,
        // Set only while content is being added.
        disabling: _,
        read_only,
        mixed,
        segments,
        descriptions,
        choice_groups,
        popups,
        vectors,
        surface_accessibility,
        live_regions,
        window_presses,
        typing_edits,
        event_fields,
        focusable_surfaces,
        raw_keyboard,
        items,
    } = preview;
    let shifted = |range: std::ops::Range<usize>, by: usize| range.start + by..range.end + by;
    #[cfg(target_os = "linux")]
    ui.data_rows.extend(
        data_rows
            .into_iter()
            .map(|(rows, first)| (shifted(rows, base), first)),
    );
    ui.scrolls.extend(scrolls.into_iter().map(|mut area| {
        area.rect = moved(area.rect);
        area.items = shifted(area.items, base);
        area.gestures = shifted(area.gestures, gestures);
        area.cursors = shifted(area.cursors, cursors);
        area.drag_regions = drags..drags;
        area
    }));
    ui.slides.extend(slides.into_iter().map(|mut slide| {
        slide.item += base;
        slide
    }));
    ui.cursors
        .extend(preview_cursors.into_iter().map(|mut region| {
            region.above += base;
            region.rect = moved(region.rect);
            region
        }));
    ui.cursor_images.extend(
        cursor_images
            .into_iter()
            .map(|(i, image)| (i + cursors, image)),
    );
    ui.original_kinds
        .extend(original_kinds.into_iter().map(|(i, kind)| (i + base, kind)));
    ui.tooltips
        .extend(tooltips.into_iter().map(|(i, text)| (i + base, text)));
    ui.opacities
        .extend(opacities.into_iter().map(|(i, value)| (i + base, value)));
    ui.looks
        .extend(looks.into_iter().map(|(i, look)| (i + base, look)));
    ui.shadows
        .extend(shadows.into_iter().map(|(i, shadow)| (i + base, shadow)));
    ui.blockers.extend(blockers.into_iter().map(|i| i + base));
    ui.selections
        .extend(selections.into_iter().map(|(i, on)| (i + base, on)));
    ui.placeholders
        .extend(placeholders.into_iter().map(|(i, text)| (i + base, text)));
    ui.lists
        .extend(lists.into_iter().map(|list| list.moved(ORIGIN)));
    ui.segments.extend(segments.into_iter().map(|i| i + base));
    ui.mixed.extend(mixed.into_iter().map(|i| i + base));
    ui.disabled.extend(disabled.into_iter().map(|i| i + base));
    ui.read_only.extend(read_only.into_iter().map(|i| i + base));
    ui.descriptions
        .extend(descriptions.into_iter().map(|(i, text)| (i + base, text)));
    ui.choice_groups.extend(choice_groups);
    ui.popups
        .extend(popups.into_iter().map(|list| shifted(list, base)));
    for icon in vectors {
        if !ui.vectors.contains(&icon) {
            ui.vectors.push(icon);
        }
    }
    ui.items.extend(items.into_iter().map(|mut item| {
        // Native trees retain their own selection and expansion state.
        // Only reset their identity when the demo starts over.
        if matches!(item.kind, Kind::Tree(_)) {
            item.action = format!("{}-{tree_generation}", item.action);
            item.handler = item.handler.id(&item.action);
        }
        item.rect = moved(item.rect);
        item
    }));
    ui.action_labels.extend(action_labels);
    ui.surface_accessibility.extend(surface_accessibility);
    ui.live_regions.extend(live_regions);
    ui.window_presses.extend(window_presses);
    ui.typing_edits.extend(typing_edits);
    ui.event_fields.extend(event_fields);
    ui.focusable_surfaces.extend(focusable_surfaces);
    ui.raw_keyboard |= raw_keyboard;
    ui.playback.extend(playback);
    ui.gestures
        .extend(preview_gestures.into_iter().map(|gesture| match gesture {
            Gesture::Wheel(prefix) => Gesture::WheelIn {
                rect: [ORIGIN[0], ORIGIN[1], SIZE[0], SIZE[1]],
                prefix,
            },
            Gesture::WheelIn { rect, prefix } => Gesture::WheelIn {
                rect: moved(rect),
                prefix,
            },
            Gesture::ClickRegion { rect, action } => Gesture::ClickRegion {
                rect: moved(rect),
                action,
            },
            Gesture::ScrollBar {
                track,
                mut thumb,
                max,
                prefix,
            } => {
                thumb[0] += ORIGIN[1];
                Gesture::ScrollBar {
                    track: moved(track),
                    thumb,
                    max,
                    prefix,
                }
            }
            Gesture::Rows {
                key,
                label,
                rect,
                rows,
                draggable,
            } => Gesture::Rows {
                key,
                label,
                rect: moved(rect),
                rows,
                draggable,
            },
            other => other,
        }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn embedded_list_offsets_slots_but_keeps_logical_row_numbers() {
        let mut ui = Ui::default();
        ui.text([0, 0, 100, 24], "Title", Style::Body);
        let mut preview = Ui::default();
        preview.data_list([0, 0, 120, 48], 24, data::Viewport::new(100, 7, 2), |i| {
            (format!("Row {i}"), Action::message(i), false)
        });
        embed(&mut ui, preview, 0);
        assert_eq!(ui.data_rows, [(1..3, 7)]);
        assert_eq!(ui.items[1].text, "Row 7");
    }

    #[test]
    fn custom_cursor_follows_the_preview_region_after_existing_cursors() {
        let mut ui = Ui::default();
        ui.cursor([0, 0, 10, 10], Cursor::Pointer);
        let mut preview = Ui::default();
        let raster = media::Raster::from_rgba(8, 8, vec![255; 256]).unwrap();
        let pointer = CursorImage::new(raster, [8, 8], [2, 4]).unwrap();
        preview.image_cursor([0, 0, 10, 10], pointer.clone(), Cursor::Text);
        embed(&mut ui, preview, 0);
        assert_eq!(ui.cursor_with_image_at(0, 0), Some((Cursor::Pointer, None)));
        assert_eq!(
            ui.cursor_with_image_at(ORIGIN[0], ORIGIN[1]),
            Some((Cursor::Text, Some(&pointer)))
        );
    }

    #[test]
    fn item_details_follow_their_items() {
        let icon = VectorIcon {
            view_box: [0., 0., 1., 1.],
            paths: &[],
        };
        let mut ui = Ui::default();
        ui.text([0, 0, 10, 10], "window", Style::Body);
        let mut preview = Ui::default();
        preview.choice_groups("p", &[("d", "Group")]);
        preview.tooltip("tip", |ui| {
            ui.opacity(0.5, |ui| ui.icon([1, 2, 3, 4], icon, Style::Body))
        });
        preview.enabled(false, |ui| {
            ui.description("about", |ui| {
                ui.check([0, 9, 9, 9], "Off", Action::none(), false)
            })
        });
        let days = &[("d", "Daily")];
        preview.select([0, 40, 180, 32], "Daily", true, "p", days);
        let list = preview.popups[0].clone();
        embed(&mut ui, preview, 0);
        assert!(ui.is_enabled(0) && ui.is_enabled(1) && !ui.is_enabled(2));
        assert_eq!(ui.item_description(2), Some("about"));
        assert_eq!(ui.popups.first(), Some(&(list.start + 1..list.end + 1)));
        assert_eq!(ui.popups.len(), 1);
        assert!(ui.choice_groups.contains_key("p"));
        assert_eq!(ui.item_tooltip(1), Some("tip"));
        assert_eq!(ui.item_opacity(1), 0.5);
        assert_eq!((ui.item_tooltip(0), ui.item_opacity(0)), (None, 1.));
        assert_eq!(ui.items[1].rect, [303, 185, 3, 4]);
        let Kind::Icon(name, _) = &ui.items[1].kind else {
            panic!("icon")
        };
        assert!(ui.vector_icon(name).is_some());
    }

    #[test]
    fn looks_and_their_open_list_follow_the_preview() {
        let mut ui = Ui::default();
        ui.text([0, 0, 10, 10], "window", Style::Body);
        let mut preview = Ui::default();
        let days = &[("d", "Daily")];
        preview.shadow(Shadow::default(), |ui| {
            ui.panel([0, 0, 9, 9], Fill::Card, 0)
        });
        preview.picker_look(PickerLook::default(), |ui| {
            ui.select([0, 40, 180, 32], "Daily", true, "p", days)
        });
        embed(&mut ui, preview, 0);
        assert!(ui.shadows.contains_key(&1) && ui.painted(2).is_some());
        ui.place_lists(&Ui::default(), (1120, 790));
        let list = ui.popups[0].clone();
        assert_eq!(ui.items[list.start].rect[..2], [302, 183 + 40 + 32 + 6]);
    }
}
