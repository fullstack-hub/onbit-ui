use super::*;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CodeTab {
    Properties,
    Full,
    Theme,
}

// Each short example is a Rust function. pick!(regular, alternate) marks
// the literal to specialize, so the reader sees the actual selected value.
const EXAMPLES: &str = concat!(
    include_str!("properties/showcase.rs"),
    include_str!("properties/native.rs"),
    include_str!("properties/editor.rs"),
    include_str!("properties/motion.rs"),
    include_str!("properties/forms.rs"),
    include_str!("properties/data.rs"),
    include_str!("properties/surfaces.rs"),
);

impl Gallery {
    fn example(&self) -> &'static str {
        let demo = self.demo();
        let name = match (demo.name, self.option()) {
            ("button", 1) => "button_alt",
            ("radio", 1) => "radio_alt",
            ("switch", 1) => "switch_alt",
            ("calendar", 1) => "calendar_alt",
            _ => demo.name,
        };
        // The embedded examples are immutable. Index their source slices
        // once instead of scanning every module on each settings change.
        static FUNCTIONS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
            EXAMPLES
                .match_indices("fn ")
                .filter(|&(pos, _)| pos == 0 || EXAMPLES[..pos].ends_with('\n'))
                .map(|(pos, prefix)| {
                    let rest = &EXAMPLES[pos..];
                    let name = rest[prefix.len()..]
                        .split_once('(')
                        .expect("example parameters")
                        .0;
                    let end = rest.find("\n}").expect("example ending") + 2;
                    (name, &rest[..end])
                })
                .collect()
        });
        FUNCTIONS[name]
    }

    pub(super) fn properties(&self) -> String {
        let (_, body) = self.example().split_once('\n').unwrap();
        let styled = self.demo().options().len() == 4;
        let mut code = body
            .strip_suffix("\n}")
            .unwrap()
            .lines()
            .map(|l| {
                if styled {
                    l
                } else {
                    l.strip_prefix("    ").unwrap_or(l)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        while let Some(start) = code.find("pick!(") {
            let end = start + code[start..].find(')').unwrap();
            let (regular, alternate) = code[start + 6..end].split_once(", ").unwrap();
            let value = if self.option() == 1 {
                alternate
            } else {
                regular
            }
            .to_owned();
            code.replace_range(start..=end, &value);
        }
        let code = self.configured(code);
        if styled {
            format!(
                "ui.variant(Variant::{:?}, |ui| {{\n{code}\n}});",
                self.variant()
            )
        } else {
            code
        }
    }

    pub(super) fn property_function(&self) -> String {
        let header = self.example().lines().next().unwrap().replace("_alt(", "(");
        let body = self
            .properties()
            .lines()
            .map(|line| format!("    {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut imports = String::from("use onbit_ui::*;\n");
        for (module, names) in [
            (
                "widgets",
                &[
                    "Canvas",
                    "CarouselSlide",
                    "Line",
                    "Activity",
                    "Choice",
                    "Navigation",
                    "Surface",
                    "Token",
                ][..],
            ),
            (
                "forms",
                &[
                    "ClockTime",
                    "Date",
                    "EditHistory",
                    "RatingStyle",
                    "SliderRange",
                ],
            ),
            ("media", &["Raster"]),
            (
                "data",
                &["Pagination", "TableColumn", "Tree", "TreeNode", "Viewport"],
            ),
        ] {
            let types = names
                .iter()
                .copied()
                .filter(|name| {
                    body.split(|c: char| !c.is_alphanumeric() && c != '_')
                        .any(|word| word == *name)
                })
                .collect::<Vec<_>>();
            if !types.is_empty() {
                imports.push_str(&format!(
                    "use onbit_ui::{module}::{{{}}};\n",
                    types.join(", ")
                ));
            }
        }
        format!("{imports}\n{header}\n{body}\n}}\n")
    }
}
