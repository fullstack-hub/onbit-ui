//! Typed Gallery actions, measured from dispatch to native view reconciliation.
//! Desktop presentation and physical input are deliberately outside this clock.
use super::*;
use std::io::{BufWriter, Write};
use std::time::Duration;

struct Step {
    id: &'static str,
    kind: &'static str,
    index: usize,
    event: Action,
}

fn plan() -> Vec<Step> {
    let mut steps = Vec::new();
    for demo in catalog() {
        let id = demo.id;
        let mut push = |kind, index, event| {
            steps.push(Step {
                id,
                kind,
                index,
                event,
            })
        };
        push("enter", 0, Command::Go(id).action());
        // Resolve messages on the same initial preview on all backends.
        // Editors and gestures need a native payload and have separate checks.
        let preview = Gallery::open(id).paint();
        if let Some((index, item)) = preview.items.iter().enumerate().find(|(_, item)| {
            item.handler.is_bound()
                && matches!(
                    item.kind,
                    Kind::Btn(_) | Kind::Check(_) | Kind::Switch(_) | Kind::Radio { on: false, .. }
                )
        }) {
            push("activate", index, item.event());
            push("reset", 0, Command::Reset.action());
        }
        for i in 1..demo.options().len() {
            push("variant", i, Command::Variant(i).action());
        }
        for i in 0..demo.settings().len() {
            push("setting", i, Command::Setting(i).action());
        }
        push("dark", 0, Command::Dark.action());
        push("light", 0, Command::Light.action());
    }
    steps
}

struct Sample {
    views: ActionTiming,
    cpu: Duration,
}

pub(super) fn start(mut model: Gallery) {
    let mut args = std::env::args_os().skip(2);
    let path = args.next().expect("new CSV path");
    let scope = args.next().expect("preview or gallery");
    match scope.to_str() {
        Some("preview") => {
            model.preview_only = true;
            model.live_theme = false;
        }
        Some("gallery") => {}
        _ => panic!("expected preview or gallery"),
    }
    let rounds = args
        .next()
        .map_or(5, |n| n.to_str().unwrap().parse::<usize>().expect("rounds"));
    assert!((1..=100).contains(&rounds) && args.next().is_none());
    if std::path::Path::new(&path).exists() {
        eprintln!("catalog-perf: output already exists");
        std::process::exit(1);
    }
    let steps = plan();
    let mut samples = Vec::with_capacity(rounds * steps.len());
    measure_actions(model, |send| {
        for step in &steps {
            send(&step.event);
        }
        for _ in 0..rounds {
            for step in &steps {
                let start = counter::cpu_time();
                let views = send(&step.event);
                // Includes deferred work during the event pump and can be
                // coarse on Windows. Aggregate by round, never as latency.
                let cpu = counter::cpu_time().saturating_sub(start);
                samples.push(Sample { views, cpu });
            }
        }
    });
    if samples.len() != rounds * steps.len() {
        eprintln!("catalog-perf: no complete measurement");
        std::process::exit(1);
    }
    let mut out = BufWriter::new(std::fs::File::create_new(path).expect("new CSV path"));
    writeln!(
        out,
        "scope,round,step,example,action,index,dispatch_to_views_ns,model_and_layout_ns,passes,items,process_cpu_with_pump_ns"
    )
    .unwrap();
    for (n, sample) in samples.iter().enumerate() {
        let step = &steps[n % steps.len()];
        writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{}",
            scope.to_str().unwrap(),
            n / steps.len() + 1,
            n % steps.len(),
            step.id,
            step.kind,
            step.index,
            sample.views.views.as_nanos(),
            sample.views.model_and_layout.as_nanos(),
            sample.views.passes,
            sample.views.items,
            sample.cpu.as_nanos()
        )
        .unwrap();
    }
    out.flush().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_scopes_drive_the_entire_catalog_without_external_actions() {
        let steps = plan();
        let count = |what| steps.iter().filter(|s| s.kind == what).count();
        assert!(catalog().len() >= 83);
        for key in ["enter", "dark", "light"] {
            assert_eq!(count(key), catalog().len());
        }
        assert_eq!(count("activate"), count("reset"));
        assert!(count("activate") > 30);
        assert_eq!(
            count("setting"),
            catalog().iter().map(|d| d.settings().len()).sum::<usize>()
        );
        assert_eq!(
            count("variant"),
            catalog()
                .iter()
                .map(|d| d.options().len().saturating_sub(1))
                .sum::<usize>()
        );
        for preview_only in [true, false] {
            let mut model = Gallery::open("ui.button");
            model.preview_only = preview_only;
            model.live_theme = !preview_only;
            for step in &steps {
                assert!(!model.interactive);
                model.dispatch(&step.event);
                assert_eq!(model.demo().id, step.id);
                assert!(!model.state.status.starts_with("Unhandled"), "{}", step.id);
                assert!(model.file_dialog.is_none());
                let ui = model.render();
                assert!(!ui.items.is_empty());
                assert_eq!(
                    ui.items.iter().any(|i| i.action == "@search"),
                    !preview_only
                );
                if step.kind == "dark" || step.kind == "light" {
                    assert_eq!(model.dark, step.kind == "dark");
                }
            }
        }
        println!(
            "{} examples, {} actions, {} activations",
            catalog().len(),
            steps.len(),
            count("activate")
        );
    }
}
