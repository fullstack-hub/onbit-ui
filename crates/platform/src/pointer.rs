use onbit_core::{Action, Gesture, Input, Kind, Modifiers, RowAction, Ui};

pub(crate) enum Event {
    Down,
    Up,
    Move,
    Wheel(f64),
    Leave,
}

#[derive(Default)]
pub(crate) struct Pointer {
    press: Option<Press>,
    hover: Option<(String, Action)>,
    wheel: f64,
    wheel_target: String,
    drag: Option<ScrollDrag>,
    rows: Option<RowPress>,
    modifiers: Modifiers,
    clicks: u32,
}

/// A press in a row list, until the release.
struct RowPress {
    list: String,
    /// `None` when the rows of the press cannot be dragged.
    from: Option<(i32, i32)>,
    dragging: bool,
}

fn row_action(list: &str, action: RowAction) -> Update {
    Update {
        consume: true,
        action: Some(Action::message(action).id(list)),
        blur: false,
    }
}

fn contains([left, top, w, h]: [i32; 4], x: i32, y: i32) -> bool {
    x >= left && y >= top && x < left.saturating_add(w) && y < top.saturating_add(h)
}

struct ScrollDrag {
    track: [i32; 4],
    grip: i32,
    prefix: String,
}

impl ScrollDrag {
    fn update(&self, ui: &Ui, y: i32) -> Update {
        let action = ui.gestures.iter().enumerate().find_map(|(index, binding)| {
            let Gesture::ScrollBar {
                track,
                thumb: [_, height],
                max,
                prefix,
            } = binding
            else {
                return None;
            };
            if *track != self.track || prefix.key() != self.prefix {
                return None;
            }
            let y = ui.gesture_drag_point(index, 0, y).1;
            let travel = (track[3] - height).max(1);
            let offset = y
                .saturating_sub(track[1])
                .saturating_sub(self.grip)
                .clamp(0, travel);
            let row =
                (i64::from(offset) * i64::from(*max) + i64::from(travel / 2)) / i64::from(travel);
            Some(prefix.with(Input::Delta(row as i32)))
        });
        Update {
            action,
            consume: true,
            blur: false,
        }
    }
}

struct Press {
    binding: Gesture,
    action: String,
    x: i32,
    y: i32,
}

#[derive(Default)]
pub(crate) struct Update {
    pub(crate) consume: bool,
    pub(crate) action: Option<Action>,
    /// The press belongs to the window. Take the keyboard focus from a
    /// native control.
    pub(crate) blur: bool,
}

impl Pointer {
    #[cfg(windows)]
    pub(crate) fn reordering(&self) -> bool {
        matches!(
            self.press.as_ref().map(|p| &p.binding),
            Some(Gesture::Reorder { .. })
        )
    }

    pub(crate) fn tracking(&self) -> bool {
        self.press.is_some() || self.drag.is_some() || self.rows.is_some()
    }

    /// The modifiers and click count of the `Down` that follows.
    pub(crate) fn pressing(&mut self, modifiers: Modifiers, clicks: u32) {
        self.modifiers = modifiers;
        self.clicks = clicks;
    }

    fn row_list(&mut self, ui: &Ui, event: &Event, x: i32, y: i32) -> Option<Update> {
        // The pointer from the corner of the visible list.
        let local = |list: &str| {
            let area = ui.scrolls.iter().find(|area| area.key == list);
            area.map_or([-1, -1], |area| [x - area.rect[0], y - area.rect[1]])
        };
        let press = self.rows.as_mut()?;
        match event {
            Event::Move => {
                let moved = press
                    .from
                    .is_some_and(|(a, b)| x.abs_diff(a).max(y.abs_diff(b)) >= 4 || press.dragging);
                press.dragging |= moved;
                Some(if moved {
                    row_action(&press.list, RowAction::Drag([x, y], local(&press.list)))
                } else {
                    Update {
                        consume: true,
                        ..Update::default()
                    }
                })
            }
            Event::Up => {
                let press = self.rows.take()?;
                let at = local(&press.list);
                Some(row_action(&press.list, RowAction::Release([x, y], at)))
            }
            Event::Down => {
                self.rows = None;
                None
            }
            // A drag keeps going outside the window.
            Event::Leave => Some(Update {
                consume: true,
                ..Update::default()
            }),
            Event::Wheel(_) => None,
        }
    }

    /// A press on a row of a list, or beside its rows.
    fn press_row(&mut self, ui: &Ui, x: i32, y: i32) -> Option<Update> {
        let area = &ui.scrolls[ui.scroll_at(x, y)?];
        let (key, rows, draggable) = area.gestures.clone().find_map(|index| {
            let Gesture::Rows {
                key,
                rect,
                rows,
                draggable,
                ..
            } = &ui.gestures[index]
            else {
                return None;
            };
            let (a, b) = ui.gesture_point(index, x, y)?;
            contains(*rect, a, b).then_some((key, rows, *draggable))
        })?;
        let control = area
            .items
            .clone()
            .rev()
            .find(|&item| !ui.items[item].action.is_empty() && ui.item_contains(item, x, y));
        let row = match control {
            None => None,
            Some(item) => {
                // Other controls inside a row keep their own presses.
                let action = &ui.items[item].action;
                if !rows.contains(action) {
                    return None;
                }
                Some(
                    action
                        .strip_prefix(key.as_str())?
                        .strip_prefix('/')?
                        .to_owned(),
                )
            }
        };
        self.press = None;
        self.rows = Some(RowPress {
            list: key.clone(),
            from: (draggable && row.is_some()).then_some((x, y)),
            dragging: false,
        });
        let mut update = row_action(
            key,
            RowAction::Press {
                row,
                modifiers: self.modifiers,
                clicks: self.clicks,
            },
        );
        update.blur = true;
        Some(update)
    }

    pub(crate) fn update(&mut self, ui: &Ui, event: Event, x: i32, y: i32) -> Update {
        if let Some(update) = self.row_list(ui, &event, x, y) {
            return update;
        }
        if let Some(drag) = &self.drag {
            match event {
                Event::Move => return drag.update(ui, y),
                Event::Up => return self.drag.take().unwrap().update(ui, y),
                Event::Down => self.drag = None,
                _ => {}
            }
        }
        let button = || {
            ui.items.iter().enumerate().rev().find_map(|(index, item)| {
                (matches!(item.kind, Kind::Btn(_) | Kind::Check(_) | Kind::Field(_))
                    && ui.item_contains(index, x, y))
                .then_some(item.action.as_str())
            })
        };

        match event {
            Event::Down => {
                if let Some(i) = ui.choice_key(onbit_core::forms::ChoiceKey::Dismiss, None) {
                    let trigger = &ui.items[i];
                    let hit = button().is_some_and(|a| a == trigger.action || ui.gestures.iter().any(|g| matches!(g, Gesture::Choice { trigger: t, options, .. } if *t == trigger.action && options.iter().any(|option| option == a))));
                    let editor=ui.gestures.iter().any(|g|matches!(g,Gesture::Choice{trigger:t,editor:Some(field),..} if *t==trigger.action && button()==Some(field.as_str())));
                    if !hit && !editor && !ui.on_scrolling_list(x, y) {
                        self.press = None;
                        return Update {
                            consume: true,
                            action: Some(trigger.event()),
                            blur: false,
                        };
                    }
                }
                if let Some(update) = self.press_row(ui, x, y) {
                    return update;
                }
                for (index, gesture) in ui.gestures.iter().enumerate().rev() {
                    // The clip and offset of the gesture's scroll area.
                    let Some((a, b)) = ui.gesture_point(index, x, y) else {
                        continue;
                    };
                    if let Gesture::ClickRegion { rect, action } = gesture
                        && contains(*rect, a, b)
                    {
                        self.press = Some(Press {
                            binding: gesture.clone(),
                            action: action.key().to_owned(),
                            x,
                            y,
                        });
                        return Update {
                            consume: true,
                            action: None,
                            blur: false,
                        };
                    }
                    if let Gesture::ScrollBar {
                        track,
                        thumb: [top, height],
                        prefix,
                        ..
                    } = gesture
                        && contains(*track, a, b)
                    {
                        self.press = None;
                        let on_thumb = b >= *top && b < top.saturating_add(*height);
                        let drag = ScrollDrag {
                            track: *track,
                            grip: if on_thumb { b - top } else { height / 2 },
                            prefix: prefix.key().to_owned(),
                        };
                        let update = if on_thumb {
                            Update {
                                consume: true,
                                action: None,
                                blur: false,
                            }
                        } else {
                            drag.update(ui, y)
                        };
                        self.drag = Some(drag);
                        return update;
                    }
                }
                self.press = button().and_then(|action| {
                    let binding = ui.gestures.iter().find(|g| match g {
                        Gesture::Reorder { targets, .. } | Gesture::Slider(targets) => {
                            targets.iter().any(|target| target == action)
                        }
                        Gesture::Resize { handle, .. } => action == handle,
                        _ => false,
                    })?;
                    Some(Press {
                        binding: binding.clone(),
                        action: action.into(),
                        x,
                        y,
                    })
                });
                Update {
                    consume: self.tracking(),
                    action: None,
                    blur: false,
                }
            }
            Event::Up => {
                let Some(press) = self.press.take() else {
                    return Update::default();
                };
                if let Gesture::ClickRegion { rect, action } = &press.binding {
                    let inside = ui
                        .gestures
                        .iter()
                        .position(|gesture| *gesture == press.binding)
                        .and_then(|index| ui.gesture_point(index, x, y))
                        .is_some_and(|(x, y)| contains(*rect, x, y));
                    return Update {
                        consume: true,
                        action: inside.then(|| action.clone()),
                        blur: false,
                    };
                }
                let still_present = ui.items.iter().any(|item| item.action == press.action);
                let target = button();
                let dx = x.saturating_sub(press.x);
                let dy = y.saturating_sub(press.y);
                let moved = dx.unsigned_abs().max(dy.unsigned_abs()) >= 4;
                let action = if !still_present {
                    None
                } else if !moved {
                    (target == Some(press.action.as_str())).then(|| {
                        ui.items
                            .iter()
                            .find(|item| item.action == press.action)
                            .unwrap()
                            .event()
                    })
                } else if let Some(binding) = ui
                    .gestures
                    .iter()
                    .find(|binding| **binding == press.binding)
                {
                    match binding {
                        Gesture::Resize { delta, .. } => {
                            (dx != 0).then(|| delta.with(Input::Delta(dx)))
                        }
                        Gesture::Slider(targets) => target
                            .filter(|a| targets.iter().any(|t| t == a))
                            .and_then(|a| ui.items.iter().find(|item| item.action == a))
                            .map(|item| item.event()),
                        Gesture::Reorder { targets, drop } => target
                            .filter(|to| targets.iter().any(|t| t == *to) && press.action != *to)
                            .map(|to| {
                                drop.with(Input::Reorder(press.action.clone(), to.to_owned()))
                            }),
                        _ => None,
                    }
                } else {
                    None
                };
                Update {
                    consume: true,
                    action,
                    blur: false,
                }
            }
            Event::Move | Event::Leave => {
                if self.tracking() {
                    return Update {
                        consume: true,
                        action: None,
                        blur: false,
                    };
                }
                if self.hover.is_none()
                    && !ui
                        .gestures
                        .iter()
                        .any(|g| matches!(g, Gesture::Hover { .. }))
                {
                    return Update::default();
                }
                let current = if matches!(event, Event::Leave) {
                    None
                } else {
                    button().and_then(|a| {
                        ui.gestures.iter().find_map(|g| match g {
                            Gesture::Hover { enter, leave } if enter == a => {
                                Some((enter.clone(), leave.clone()))
                            }
                            _ => None,
                        })
                    })
                };
                if current == self.hover {
                    return Update::default();
                }
                let previous = std::mem::replace(&mut self.hover, current);
                let action = self
                    .hover
                    .as_ref()
                    .and_then(|(a, _)| {
                        ui.items
                            .iter()
                            .find(|item| item.action == *a)
                            .map(|item| item.event())
                    })
                    .or_else(|| {
                        previous
                            .filter(|(a, _)| ui.items.iter().any(|it| it.action == *a))
                            .and_then(|(a, _)| {
                                ui.gestures.iter().find_map(|g| match g {
                                    Gesture::Hover { enter, leave } if *enter == a => {
                                        Some(leave.clone())
                                    }
                                    _ => None,
                                })
                            })
                    });
                Update {
                    consume: false,
                    action,
                    blur: false,
                }
            }
            Event::Wheel(delta) => {
                // A scroll area takes the wheel from what was declared before it.
                let area = ui.scroll_at(x, y).map(|area| &ui.scrolls[area]);
                let target = ui
                    .gestures
                    .iter()
                    .enumerate()
                    .skip(area.map_or(0, |area| area.gestures.start))
                    .rev()
                    .find_map(|(index, g)| match g {
                        Gesture::WheelIn { rect, prefix }
                            if ui
                                .gesture_point(index, x, y)
                                .is_some_and(|(x, y)| contains(*rect, x, y)) =>
                        {
                            Some(prefix)
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        if area.is_some() {
                            return None;
                        }
                        ui.gestures.iter().find_map(|g| match g {
                            Gesture::Wheel(prefix) => Some(prefix),
                            _ => None,
                        })
                    });
                let Some(prefix) = target else {
                    self.wheel = 0.;
                    self.wheel_target.clear();
                    return Update::default();
                };
                if self.wheel_target != prefix.key() {
                    self.wheel = 0.;
                    self.wheel_target = prefix.key().to_owned();
                }
                self.wheel = (self.wheel + delta).clamp(-30., 30.);
                let rows = self.wheel.trunc() as i32;
                self.wheel -= f64::from(rows);
                Update {
                    consume: true,
                    action: (rows != 0).then(|| prefix.with(Input::Delta(rows))),
                    blur: false,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Button, State};

    fn run(update: Update, state: &mut State) {
        if let Some(action) = update.action {
            action.run(state);
        }
    }
    fn delta(key: &'static str) -> Action {
        Action::delta(move |s, n| s.set(key, n.to_string())).id(key)
    }
    #[test]
    fn preview_region_activates_only_on_release_inside_the_same_card() {
        let mut ui = Ui::default();
        ui.gestures.push(Gesture::ClickRegion {
            rect: [5, 5, 50, 50],
            action: Action::status("Open").id("open"),
        });
        let mut p = Pointer::default();
        assert!(p.update(&ui, Event::Down, 10, 10).consume);
        assert!(p.update(&ui, Event::Up, 70, 10).action.is_none());
        p.update(&ui, Event::Down, 10, 10);
        assert_eq!(
            p.update(&ui, Event::Up, 10, 10).action.unwrap().key(),
            "open"
        );
        p.update(&ui, Event::Down, 10, 10);
        ui.gestures.clear();
        assert!(p.update(&ui, Event::Up, 10, 10).action.is_none());
    }
    #[test]
    fn pointer_dispatches_completed_gestures_and_hover() {
        let mut ui = Ui::default();
        ui.gestures.extend([
            Gesture::Wheel(delta("wheel")),
            Gesture::Reorder {
                targets: vec!["a".into(), "b".into()],
                drop: Action::reorder(|s, a, b| s.set("drop", format!("{a}|{b}"))).id("drop"),
            },
            Gesture::Resize {
                handle: "resize".into(),
                delta: delta("resize-delta"),
            },
            Gesture::Slider(vec!["quiet".into(), "loud".into()]),
            Gesture::Hover {
                enter: "hover".into(),
                leave: Action::set("hover", "leave").id("leave"),
            },
        ]);
        for (x, id) in [
            (0, "a"),
            (40, "b"),
            (80, "resize"),
            (120, "quiet"),
            (160, "loud"),
            (200, "hover"),
        ] {
            ui.button(
                [x, 0, 30, 30],
                id,
                Action::set("clicked", id).id(id),
                Button::Normal,
            );
        }
        let mut p = Pointer::default();
        let mut s = State::default();
        assert!(p.update(&ui, Event::Down, 4, 4).consume);
        run(p.update(&ui, Event::Up, 50, 4), &mut s);
        assert_eq!(s.get("drop"), "a|b");
        p.update(&ui, Event::Down, 100, 15);
        run(p.update(&ui, Event::Up, 43, 12), &mut s);
        assert_eq!(s.get("resize-delta"), "-57");
        p.update(&ui, Event::Down, 125, 5);
        run(p.update(&ui, Event::Up, 165, 5), &mut s);
        assert_eq!(s.get("clicked"), "loud");
        run(p.update(&ui, Event::Move, 205, 5), &mut s);
        assert_eq!(s.get("clicked"), "hover");
        assert!(p.update(&ui, Event::Move, 206, 5).action.is_none());
        run(p.update(&ui, Event::Leave, 0, 0), &mut s);
        assert_eq!(s.get("hover"), "leave");
        assert!(p.update(&ui, Event::Wheel(0.4), 0, 0).action.is_none());
        run(p.update(&ui, Event::Wheel(0.6), 0, 0), &mut s);
        assert_eq!(s.get("wheel"), "1");
        assert!(!p.update(&Ui::default(), Event::Wheel(1.), 0, 0).consume);
        p.update(&ui, Event::Down, 4, 4);
        p = Pointer::default();
        assert!(!p.update(&ui, Event::Up, 50, 4).consume);
    }
    #[test]
    fn scrolling_stays_in_target_and_drag_preserves_grip() {
        let mut ui = Ui::default();
        ui.gestures.extend([
            Gesture::WheelIn {
                rect: [0, 0, 40, 100],
                prefix: delta("list"),
            },
            Gesture::WheelIn {
                rect: [60, 0, 40, 100],
                prefix: delta("code"),
            },
            Gesture::ScrollBar {
                track: [80, 10, 16, 100],
                thumb: [10, 20],
                max: 40,
                prefix: delta("seek"),
            },
        ]);
        let mut p = Pointer::default();
        let mut s = State::default();
        assert!(!p.update(&ui, Event::Wheel(1.), 50, 30).consume);
        for x in [10, 65] {
            assert!(p.update(&ui, Event::Wheel(0.5), x, 30).action.is_none());
        }
        run(p.update(&ui, Event::Wheel(0.5), 65, 30), &mut s);
        assert_eq!(s.get("code"), "1");
        run(p.update(&ui, Event::Wheel(-2.), 10, 30), &mut s);
        assert_eq!(s.get("list"), "-2");
        assert!(p.update(&ui, Event::Down, 86, 15).consume);
        assert!(p.tracking());
        run(p.update(&ui, Event::Move, 60, 55), &mut s);
        assert_eq!(s.get("seek"), "20");
        run(p.update(&ui, Event::Up, 60, 200), &mut s);
        assert_eq!(s.get("seek"), "40");
        assert!(!p.tracking());
        run(p.update(&ui, Event::Down, 86, 50), &mut s);
        assert_eq!(s.get("seek"), "15");
    }
    #[test]
    fn picker_dismissal_respects_trigger_options_and_editor() {
        let mut ui = Ui::default();
        ui.select(
            [30, 20, 240, 38],
            "Weekly",
            true,
            "period",
            &[("1", "Daily"), ("2", "Weekly")],
        );
        let mut pointer = Pointer::default();
        for (x, y) in [(40, 30), (40, 80), (40, 120)] {
            assert!(!pointer.update(&ui, Event::Down, x, y).consume);
        }
        assert_eq!(
            pointer.update(&ui, Event::Down, 2, 2).action.unwrap().key(),
            "period:toggle"
        );
        let mut ui = Ui::default();
        ui.combobox([30, 20, 240, 38], "query", "city", &[], "", true);
        assert!(!pointer.update(&ui, Event::Down, 42, 30).consume);
        assert_eq!(
            pointer
                .update(&ui, Event::Down, 12, 30)
                .action
                .unwrap()
                .key(),
            "city:toggle"
        );
    }

    #[test]
    fn gestures_follow_a_scrolled_area_and_its_clip() {
        let mut ui = Ui::default();
        ui.gestures.push(Gesture::Wheel(delta("window")));
        ui.scroll_area(
            [10, 10, 100, 100],
            "area",
            onbit_core::ScrollAxes::Vertical,
            [0, 500],
            |ui, [x, y, w, _]| {
                ui.gestures.push(Gesture::ClickRegion {
                    rect: [x, y + 200, w, 20],
                    action: Action::status("Card").id("card"),
                });
                ui.gestures.push(Gesture::WheelIn {
                    rect: [x, y + 220, w, 20],
                    prefix: delta("inner"),
                });
                ui.gestures.push(Gesture::ScrollBar {
                    track: [x, y + 250, 10, 100],
                    thumb: [y + 250, 20],
                    max: 80,
                    prefix: delta("bar"),
                });
            },
        );
        let mut p = Pointer::default();
        // Before scrolling nothing is there, also not below the clip.
        assert!(!p.update(&ui, Event::Down, 20, 15).consume);
        assert!(!p.update(&ui, Event::Down, 20, 215).consume);
        // The area scrolls itself, and the rest of the window does not change.
        assert!(!p.update(&ui, Event::Wheel(1.), 20, 15).consume);
        assert!(p.update(&ui, Event::Wheel(1.), 200, 15).consume);

        ui.scrolls[0].offset = [0., 200.];
        assert!(p.update(&ui, Event::Down, 20, 15).consume);
        let open = p.update(&ui, Event::Up, 20, 15).action.unwrap();
        assert_eq!(open.key(), "card");
        assert!(p.update(&ui, Event::Wheel(1.), 20, 35).consume);
        assert!(!p.update(&ui, Event::Wheel(1.), 20, 15).consume);

        // A drag keeps going outside the visible part.
        assert!(p.update(&ui, Event::Down, 12, 65).consume);
        let moved = p.update(&ui, Event::Move, 12, 105).action.unwrap();
        assert_eq!(moved.input, Input::Delta(40));
        let moved = p.update(&ui, Event::Up, 12, 400).action.unwrap();
        assert_eq!(moved.input, Input::Delta(80));
    }

    #[test]
    fn row_presses_and_drags_reach_their_list() {
        use onbit_core::{RowList, Style};
        let mut list = RowList::new("files").draggable(true);
        list.set_rows((0..50).map(|i| (format!("r{i}"), 32)));
        let mut ui = Ui::default();
        list.show(&mut ui, [10, 10, 200, 160], |ui, [x, y, w, h], row| {
            ui.text([x, y, w - 40, h], row.key, Style::Body);
            if row.index == 1 {
                ui.check(
                    [x + w - 30, y, 30, h],
                    "",
                    Action::none().id("check"),
                    false,
                );
            }
            row.key.to_owned()
        });
        let sent = |update: Update| {
            let action = update.action.expect("an action");
            assert_eq!(action.key(), "files");
            action.get::<RowAction>().unwrap().clone()
        };
        let mut p = Pointer::default();
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        p.pressing(shift, 1);
        let down = p.update(&ui, Event::Down, 20, 50);
        assert!(down.consume && down.blur && p.tracking());
        let press = |row: Option<&str>, modifiers, clicks| RowAction::Press {
            row: row.map(Into::into),
            modifiers,
            clicks,
        };
        assert_eq!(sent(down), press(Some("r1"), shift, 1));
        let still = p.update(&ui, Event::Move, 22, 51);
        assert!(still.consume && still.action.is_none());
        let moved = p.update(&ui, Event::Move, 20, 100);
        assert_eq!(sent(moved), RowAction::Drag([20, 100], [10, 90]));
        // Outside the window the drag goes on.
        assert!(p.update(&ui, Event::Leave, 0, 0).action.is_none());
        let up = p.update(&ui, Event::Up, 20, 900);
        assert_eq!(sent(up), RowAction::Release([20, 900], [10, 890]));
        assert!(!p.tracking());

        // A control in a row keeps its press.
        let check = p.update(&ui, Event::Down, 190, 50);
        assert!(!check.blur && check.action.is_none());
        // Outside the list, and below the visible part.
        assert!(!p.update(&ui, Event::Down, 20, 200).consume);
        // A panel above the list covers its rows.
        ui.panel([10, 10, 200, 160], onbit_core::Fill::Card, 0);
        assert!(!p.update(&ui, Event::Down, 20, 50).consume);
        ui.items.pop();
        // Scrolled, the same point is another row.
        ui.scrolls[0].offset = [0., 320.];
        p.pressing(Modifiers::default(), 2);
        let down = p.update(&ui, Event::Down, 20, 50);
        assert!(!rows_contain(&ui, "files/r11"), "row 11 was not created");
        assert_eq!(sent(down), press(None, Modifiers::default(), 2));
    }

    fn rows_contain(ui: &Ui, key: &str) -> bool {
        ui.items.iter().any(|item| item.action == key)
    }
}
