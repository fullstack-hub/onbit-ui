use naru_core::{Gesture, Kind, Ui};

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
    hover: Option<(String, String)>,
    wheel: f64,
    wheel_target: String,
    drag: Option<ScrollDrag>,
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
        let action = ui.gestures.iter().find_map(|binding| {
            let Gesture::ScrollBar {
                track,
                thumb: [_, height],
                max,
                prefix,
            } = binding
            else {
                return None;
            };
            if *track != self.track || *prefix != self.prefix {
                return None;
            }
            let travel = (track[3] - height).max(1);
            let offset = y
                .saturating_sub(track[1])
                .saturating_sub(self.grip)
                .clamp(0, travel);
            let row =
                (i64::from(offset) * i64::from(*max) + i64::from(travel / 2)) / i64::from(travel);
            Some(format!("{prefix}{row}"))
        });
        Update {
            action,
            consume: true,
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
    pub(crate) action: Option<String>,
}

impl Pointer {
    pub(crate) fn tracking(&self) -> bool {
        self.press.is_some() || self.drag.is_some()
    }

    pub(crate) fn update(&mut self, ui: &Ui, event: Event, x: i32, y: i32) -> Update {
        if let Some(drag) = &self.drag {
            match event {
                Event::Move => return drag.update(ui, y),
                Event::Up => return self.drag.take().unwrap().update(ui, y),
                Event::Down => self.drag = None,
                _ => {}
            }
        }
        let button = || {
            ui.items.iter().rev().find_map(|item| {
                let [left, top, width, height] = item.rect;
                (matches!(item.kind, Kind::Btn(_) | Kind::Check(_) | Kind::Field(_))
                    && x >= left
                    && x < left.saturating_add(width)
                    && y >= top
                    && y < top.saturating_add(height))
                .then_some(item.action.as_str())
            })
        };

        match event {
            Event::Down => {
                if let Some(i) = ui.choice_key(naru_core::forms::ChoiceKey::Dismiss, None) {
                    let trigger = &ui.items[i];
                    let group = trigger.action.trim_end_matches(":toggle");
                    let hit = button().is_some_and(|a| {
                        a == trigger.action
                            || a.strip_prefix(group)
                                .is_some_and(|rest| rest.starts_with(":pick:"))
                    });
                    let editor=ui.gestures.iter().any(|g|matches!(g,Gesture::Choice{trigger:t,editor:Some(field),..} if *t==trigger.action && button()==Some(field.as_str())));
                    if !hit && !editor {
                        self.press = None;
                        return Update {
                            consume: true,
                            action: Some(trigger.action.clone()),
                        };
                    }
                }
                for gesture in ui.gestures.iter().rev() {
                    if let Gesture::ScrollBar {
                        track,
                        thumb: [top, height],
                        prefix,
                        ..
                    } = gesture
                        && contains(*track, x, y)
                    {
                        self.press = None;
                        let on_thumb = y >= *top && y < top.saturating_add(*height);
                        let drag = ScrollDrag {
                            track: *track,
                            grip: if on_thumb { y - top } else { height / 2 },
                            prefix: prefix.clone(),
                        };
                        let update = if on_thumb {
                            Update {
                                consume: true,
                                action: None,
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
                        Gesture::Reorder { source, .. } | Gesture::Slider(source) => {
                            action.starts_with(source)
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
                }
            }
            Event::Up => {
                let Some(press) = self.press.take() else {
                    return Update::default();
                };
                let still_present = ui.items.iter().any(|item| item.action == press.action);
                let target = button();
                let dx = x.saturating_sub(press.x);
                let dy = y.saturating_sub(press.y);
                let moved = dx.unsigned_abs().max(dy.unsigned_abs()) >= 4;
                let action = if !still_present {
                    None
                } else if !moved {
                    (target == Some(press.action.as_str())).then_some(press.action)
                } else if !ui.gestures.contains(&press.binding) {
                    None
                } else {
                    match press.binding {
                        Gesture::Resize { delta, .. } => (dx != 0).then(|| format!("{delta}{dx}")),
                        Gesture::Slider(source) => {
                            target.filter(|a| a.starts_with(&source)).map(str::to_owned)
                        }
                        Gesture::Reorder { source, drop } => {
                            press.action.strip_prefix(&source).and_then(|from| {
                                let to = target?.strip_prefix(&source)?;
                                (from != to).then(|| format!("{drop}{from}|{to}"))
                            })
                        }
                        _ => None,
                    }
                };
                Update {
                    consume: true,
                    action,
                }
            }
            Event::Move | Event::Leave => {
                if self.tracking() {
                    return Update {
                        consume: true,
                        action: None,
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
                let action = self.hover.as_ref().map(|(a, _)| a.clone()).or_else(|| {
                    previous
                        .filter(|(a, _)| ui.items.iter().any(|it| it.action == *a))
                        .map(|(_, leave)| leave)
                });
                Update {
                    consume: false,
                    action,
                }
            }
            Event::Wheel(delta) => {
                let target = ui
                    .gestures
                    .iter()
                    .rev()
                    .find_map(|g| match g {
                        Gesture::WheelIn { rect, prefix } if contains(*rect, x, y) => Some(prefix),
                        _ => None,
                    })
                    .or_else(|| {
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
                if self.wheel_target != *prefix {
                    self.wheel = 0.;
                    self.wheel_target.clone_from(prefix);
                }
                self.wheel = (self.wheel + delta).clamp(-30., 30.);
                let rows = self.wheel.trunc() as i32;
                self.wheel -= f64::from(rows);
                Update {
                    consume: true,
                    action: (rows != 0).then(|| format!("{prefix}{rows}")),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use naru_core::Button;

    #[test]
    fn pointer_dispatches_only_completed_gestures() {
        let mut ui = Ui::default();
        ui.gestures.extend([
            Gesture::Wheel("data:scroll:".into()),
            Gesture::Reorder {
                source: "data:drag:".into(),
                drop: "data:drop:".into(),
            },
            Gesture::Resize {
                handle: "data:split-handle".into(),
                delta: "data:resize:".into(),
            },
            Gesture::Slider("forms.volume:".into()),
            Gesture::Hover {
                enter: "show:tooltip".into(),
                leave: "show:close".into(),
            },
        ]);
        ui.button([0, 0, 30, 30], "A", "data:drag:a", Button::Normal);
        ui.button([40, 0, 30, 30], "B", "data:drag:b", Button::Normal);
        ui.button(
            [80, 0, 30, 30],
            "Resize",
            "data:split-handle",
            Button::Normal,
        );
        ui.button([120, 0, 30, 30], "Scroll", "data:scroll:1", Button::Normal);
        let mut p = Pointer::default();
        assert!(p.update(&ui, Event::Down, 4, 4).consume);
        assert_eq!(
            p.update(&ui, Event::Up, 50, 4).action.as_deref(),
            Some("data:drop:a|b")
        );
        p.update(&ui, Event::Down, 100, 15);
        assert_eq!(
            p.update(&ui, Event::Up, 43, 12).action.as_deref(),
            Some("data:resize:-57")
        );
        p.update(&ui, Event::Down, 10, 10);
        p = Pointer::default();
        assert!(!p.update(&ui, Event::Up, 50, 4).consume);
        assert!(p.update(&ui, Event::Wheel(0.4), 0, 0).action.is_none());
        assert_eq!(
            p.update(&ui, Event::Wheel(0.6), 0, 0).action.as_deref(),
            Some("data:scroll:1")
        );
        assert!(!p.update(&Ui::default(), Event::Wheel(1.), 0, 0).consume);
        p.update(&ui, Event::Leave, 0, 0);
    }
    #[test]
    fn slider_drag_and_hover_report_pointer_targets() {
        let mut ui = Ui::default();
        ui.gestures.extend([
            Gesture::Wheel("data:scroll:".into()),
            Gesture::Reorder {
                source: "data:drag:".into(),
                drop: "data:drop:".into(),
            },
            Gesture::Resize {
                handle: "data:split-handle".into(),
                delta: "data:resize:".into(),
            },
            Gesture::Slider("forms.volume:".into()),
            Gesture::Hover {
                enter: "show:tooltip".into(),
                leave: "show:close".into(),
            },
        ]);
        ui.button([0, 0, 30, 30], "Quiet", "forms.volume:0", Button::Normal);
        ui.button([40, 0, 30, 30], "Loud", "forms.volume:100", Button::Normal);
        ui.button([80, 0, 30, 30], "Tooltip", "show:tooltip", Button::Normal);
        let mut p = Pointer::default();
        assert!(p.update(&ui, Event::Down, 8, 5).consume);
        assert_eq!(
            p.update(&ui, Event::Up, 49, 5).action.as_deref(),
            Some("forms.volume:100")
        );
        assert_eq!(
            p.update(&ui, Event::Move, 85, 5).action.as_deref(),
            Some("show:tooltip")
        );
        assert!(p.update(&ui, Event::Move, 86, 5).action.is_none());
        assert_eq!(
            p.update(&ui, Event::Leave, 110, 5).action.as_deref(),
            Some("show:close")
        );
        assert!(!p.update(&ui, Event::Down, 85, 5).consume);
    }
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
        pointer.update(&ui, Event::Down, 2, 2).action.as_deref(),
        Some("period:toggle")
    );
    let mut ui = Ui::default();
    ui.combobox([30, 20, 240, 38], "query", "city", &[], "", true);
    assert!(!pointer.update(&ui, Event::Down, 42, 30).consume);
    assert_eq!(
        pointer.update(&ui, Event::Down, 12, 30).action.as_deref(),
        Some("city:toggle")
    );
}

#[test]
fn scrolling_stays_in_the_target_and_drag_preserves_grip() {
    let mut ui = Ui::default();
    ui.gestures.extend([
        Gesture::WheelIn {
            rect: [0, 0, 40, 100],
            prefix: "list:".into(),
        },
        Gesture::WheelIn {
            rect: [60, 0, 40, 100],
            prefix: "code:".into(),
        },
        Gesture::ScrollBar {
            track: [80, 10, 16, 100],
            thumb: [10, 20],
            max: 40,
            prefix: "seek:".into(),
        },
    ]);
    let mut p = Pointer::default();
    assert!(!p.update(&ui, Event::Wheel(1.), 50, 30).consume);
    for x in [10, 65] {
        assert!(p.update(&ui, Event::Wheel(0.5), x, 30).action.is_none());
    }
    assert_eq!(
        p.update(&ui, Event::Wheel(0.5), 65, 30).action.as_deref(),
        Some("code:1")
    );
    assert_eq!(
        p.update(&ui, Event::Wheel(-2.), 10, 30).action.as_deref(),
        Some("list:-2")
    );
    assert!(p.update(&ui, Event::Down, 86, 15).consume);
    assert!(p.tracking());
    assert_eq!(
        p.update(&ui, Event::Move, 60, 55).action.as_deref(),
        Some("seek:20")
    );
    assert_eq!(
        p.update(&ui, Event::Up, 60, 200).action.as_deref(),
        Some("seek:40")
    );
    assert!(!p.tracking());
    assert_eq!(
        p.update(&ui, Event::Down, 86, 50).action.as_deref(),
        Some("seek:15")
    );
}
