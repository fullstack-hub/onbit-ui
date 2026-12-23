//! The desktop capture harness takes printable case names. Interaction steps
//! are typed and are never parsed from labels or control identifiers.
use super::*;
use std::collections::BTreeMap;
#[derive(Clone, Copy)]
enum Step {
    Command(Command),
    Activate(usize),
    Pick(usize),
    Tick,
    Tree,
    Resize,
    Reorder,
    Date,
}
type Cases = BTreeMap<String, (&'static str, Vec<Step>)>;
fn cases() -> &'static Cases {
    static CASES: OnceLock<Cases> = OnceLock::new();
    CASES.get_or_init(|| {
        use super::Command as C;
        use Step::*;
        let mut map = Cases::new();
        for d in catalog() {
            map.insert(format!("go:{}", d.id), (d.id, vec![]));
            for option in 1..d.options().len() {
                map.insert(
                    format!("variant.{}.{}", d.id, option),
                    (d.id, vec![Command(C::Variant(option))]),
                );
            }
        }
        for mode in [C::Light, C::Dark] {
            map.insert(
                format!("capture.{mode:?}.designer"),
                ("ui.button", vec![Command(mode), Command(C::Designer)]),
            );
            for page in 0..catalog().len().div_ceil(overview::PER_PAGE) {
                let mut steps = vec![Command(mode), Command(C::Overview)];
                steps.extend(vec![Command(C::OverviewNext); page]);
                map.insert(
                    format!("capture.{mode:?}.overview.{page}"),
                    ("ui.button", steps),
                );
            }
            for d in catalog() {
                let name = format!("capture.{mode:?}.{}", d.id);
                for option in 0..d.options().len().max(1) {
                    let mut steps = vec![Command(mode)];
                    if option > 0 {
                        steps.push(Command(C::Variant(option)))
                    }
                    map.insert(format!("{name}.{option}"), (d.id, steps));
                }
                let mut settings = vec![Command(mode)];
                settings.extend((0..d.settings().len()).map(|i| Command(C::Setting(i))));
                map.insert(format!("{name}.settings"), (d.id, settings));
                if matches!(d.id, "ui.select" | "ui.combo") {
                    map.insert(
                        format!("{name}.open"),
                        (d.id, vec![Command(mode), Activate(0)]),
                    );
                    map.insert(
                        format!("{name}.picked"),
                        (d.id, vec![Command(mode), Activate(0), Pick(0)]),
                    );
                }
                if d.id == "ui.icons" {
                    for page in 1..Icon::ALL.len().div_ceil(12) {
                        let mut steps = vec![Command(mode)];
                        steps.extend(vec![Activate(usize::MAX); page]);
                        map.insert(format!("{name}.page.{page}"), (d.id, steps));
                    }
                }
            }
        }
        for d in catalog() {
            let step = match d.id {
                "ui.calendar" => Date,
                "ui.tree" => Tree,
                "ui.dock" => Reorder,
                "ui.split" => Resize,
                "ui.shimmer" => Tick,
                "ui.icons" | "ui.pagination" | "ui.stepper" | "ui.carousel" => Activate(usize::MAX),
                "ui.radio" | "ui.tabs" | "ui.toolbar" | "ui.sidebar" | "ui.breadcrumb"
                | "ui.accordion" => Activate(1),
                "ui.rating" | "ui.command" => Activate(2),
                "ui.button" | "ui.check" | "ui.progress" | "ui.switch" | "ui.select"
                | "ui.combo" | "ui.color" | "ui.form" | "ui.table" | "ui.virtual" | "ui.menu"
                | "ui.alert" | "ui.dialog" | "ui.sheet" | "ui.popover" | "ui.hover_card"
                | "ui.tooltip" | "ui.notification" | "ui.group" | "ui.empty" | "ui.bubble"
                | "ui.tag" | "ui.marker" | "ui.link" | "ui.attachment" | "ui.spinner"
                | "ui.skeleton" | "ui.disclosure" | "ui.native" | "ui.font" => Activate(0),
                "ui.popup_window" | "ui.title_bar" | "ui.menu_bar" | "ui.text_input"
                | "ui.animation" => Activate(0),
                "ui.file" | "ui.scroll" => Activate(1),
                _ => continue,
            };
            map.insert(format!("interaction.{}", d.id), (d.id, vec![step]));
        }
        map
    })
}
pub(super) fn gallery_pages() -> Vec<String> {
    cases()
        .keys()
        .filter(|s| s.starts_with("capture."))
        .filter(|s| {
            std::env::var_os("ONBIT_BASE_PAGES").is_none()
                || s.ends_with(".designer")
                || s.contains(".overview.")
                || (s.ends_with(".0") && !s.contains(".page."))
        })
        .filter(|s| {
            std::env::var("ONBIT_CAPTURE_FILTER").map_or(true, |query| {
                query.split(',').any(|needle| s.contains(needle))
            })
        })
        .cloned()
        .collect()
}
pub(super) fn actions() -> Vec<String> {
    cases()
        .keys()
        .filter(|s| !s.starts_with("capture.") || s.starts_with("capture.Light.overview."))
        .cloned()
        .collect()
}
impl Gallery {
    pub(super) fn load_case(&mut self, case: &str) {
        let (id, steps) = &cases()[case];
        *self = Self::open(id);
        for step in steps {
            let ui = self.paint();
            let event = match *step {
                Step::Command(c) => c.action(),
                Step::Tick => {
                    self.tick();
                    continue;
                }
                Step::Date => {
                    self.edit("forms.calendar", "2024-02-29".into());
                    ui.items
                        .iter()
                        .find(|i| matches!(i.kind, Kind::Calendar(_)))
                        .unwrap()
                        .event()
                }
                Step::Activate(n) => {
                    let items: Vec<_> = ui
                        .items
                        .iter()
                        .filter(|i| {
                            i.handler.is_bound()
                                && !matches!(i.kind, Kind::Field(_) | Kind::TextArea)
                        })
                        .collect();
                    assert!(!items.is_empty(), "{case}");
                    items[n.min(items.len() - 1)].event()
                }
                Step::Pick(n) => ui
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| {
                        matches!(
                            ui.picker_part(*i),
                            Some(onbit_ui::forms::PickerPart::Option { .. })
                        )
                    })
                    .nth(n)
                    .unwrap()
                    .1
                    .event(),
                Step::Tree => ui
                    .items
                    .iter()
                    .find(|i| matches!(i.kind, Kind::Tree(_)))
                    .unwrap()
                    .event()
                    .with(Input::Tree("Notes.txt".into(), None)),
                Step::Resize | Step::Reorder => ui
                    .gestures
                    .iter()
                    .find_map(|g| match g {
                        Gesture::Resize { delta, .. } => Some(delta.with(Input::Delta(30))),
                        Gesture::Reorder { drop, .. } => {
                            Some(drop.with(Input::Reorder("Files".into(), "Tasks".into())))
                        }
                        _ => None,
                    })
                    .unwrap(),
            };
            self.dispatch(&event);
        }
    }
}
