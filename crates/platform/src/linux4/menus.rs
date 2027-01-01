use super::*;
use crate::menu::{self, Command, Node, Role};
use std::rc::Rc;

impl Host {
    pub(super) fn dialog(&mut self) {
        let Some(r) = crate::dialog::open() else {
            return;
        };
        let (files, folders, multiple) = r.kind.selects();
        let save = r.kind == FileDialogKind::Save;
        let action = if save {
            gtk::FileChooserAction::Save
        } else if folders && !files {
            gtk::FileChooserAction::SelectFolder
        } else {
            gtk::FileChooserAction::Open
        };
        let d = gtk::FileChooserNative::new(
            (!r.title.is_empty()).then_some(&r.title),
            Some(&self.window),
            action,
            None,
            None,
        );
        d.set_select_multiple(multiple);
        let types = r.file_types();
        if !types.is_empty() {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(&format!("*.{}", types.join(", *."))));
            for ext in types {
                filter.add_suffix(&ext);
            }
            d.add_filter(&filter);
        }
        if let Some(path) = r.directory {
            let _ = d.set_current_folder(Some(&gio::File::for_path(path)));
        }
        if save && !r.file_name.is_empty() {
            d.set_current_name(&r.file_name);
        }
        let id = self.id;
        d.connect_response(move |chooser, response| {
            let result = if response == gtk::ResponseType::Accept {
                chooser
                    .files()
                    .iter::<gio::File>()
                    .map(|file| {
                        file.ok()
                            .and_then(|f| f.path())
                            .ok_or_else(|| "로컬 경로를 읽을 수 없습니다.".to_string())
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some)
            } else {
                Ok(None)
            };
            chooser.destroy();
            glib::idle_add_local_once(move || {
                with(id, |h| {
                    h.chooser.take();
                    h.commit_fields();
                    if crate::dialog::finish(&mut *h.model, result) {
                        h.render();
                    }
                });
            });
        });
        self.chooser = Some(d.clone());
        d.show();
    }
    pub(super) fn menu(&mut self) {
        let next = self
            .model
            .menu_bar()
            .as_ref()
            .map(|m| menu::bar(m, menu::Desktop::Linux))
            .unwrap_or_default();
        let show =
            self.model.menu_bar_visible() && !self.window.is_fullscreen() && !fullscreen::pending();
        if next == self.menus {
            if let Some(bar) = &self.bar {
                bar.set_visible(show);
            }
            return;
        }
        if let Some(b) = self.bar.take() {
            self.body.remove(&b);
        }
        self.menus = next;
        let group = gio::SimpleActionGroup::new();
        self.window.insert_action_group("bar", Some(&group));
        if self.menus.is_empty() {
            return;
        }
        let root = gio::Menu::new();
        let id = self.id;
        for section in &self.menus {
            let submenu = build(&section.children, &group, "bar", &move |cmd| {
                command(id, cmd)
            });
            root.append_submenu(Some(&section.title), &submenu);
        }
        let bar = gtk::PopoverMenuBar::from_model(Some(&root));
        bar.set_visible(show);
        self.body.prepend(&bar);
        self.bar = Some(bar);
    }
}

pub(super) fn command(id: WindowId, cmd: Command) {
    let Some(w) = with(id, |h| h.window.clone()) else {
        return;
    };
    match cmd {
        Command::App(key) => {
            with(id, |h| {
                h.commit_fields();
                h.model.menu_command(&key);
                h.render();
            });
        }
        Command::Standard(StandardItem::Close) | Command::System(Role::Quit) => w.close(),
        Command::Standard(StandardItem::Minimize) => w.minimize(),
        Command::Standard(StandardItem::Zoom) => {
            if w.is_maximized() {
                w.unmaximize()
            } else {
                w.maximize()
            }
        }
        Command::Standard(StandardItem::Fullscreen) => {
            if w.is_fullscreen() || in_window(id, fullscreen::pending) == Some(true) {
                events::leave_fullscreen(id, &w)
            } else {
                w.fullscreen()
            }
        }
        Command::System(Role::Hide) => w.set_visible(false),
        Command::System(role) => {
            if let Some(f) = gtk::prelude::GtkWindowExt::focus(&w) {
                let name = match role {
                    Role::Cut => "clipboard.cut",
                    Role::Copy => "clipboard.copy",
                    Role::Paste => "clipboard.paste",
                    Role::SelectAll => "selection.select-all",
                    Role::Undo => "text.undo",
                    Role::Redo => "text.redo",
                    _ => return,
                };
                let _ = f.activate_action(name, None);
            }
        }
        _ => {}
    }
}

fn build(
    nodes: &[Node],
    group: &gio::SimpleActionGroup,
    prefix: &str,
    select: &(impl Fn(Command) + Clone + 'static),
) -> gio::Menu {
    let root = gio::Menu::new();
    let mut section = gio::Menu::new();
    for node in nodes {
        match node {
            Node::Separator => {
                root.append_section(None, &section);
                section = gio::Menu::new();
            }
            Node::Submenu {
                label,
                enabled,
                children,
            } => {
                if *enabled {
                    section.append_submenu(Some(label), &build(children, group, prefix, select));
                }
            }
            Node::Item {
                label,
                checked,
                enabled,
                command,
                shortcut,
            } => {
                let name = format!("item{}", group.list_actions().len());
                let action = if let Some(v) = checked {
                    gio::SimpleAction::new_stateful(&name, None, &v.to_variant())
                } else {
                    gio::SimpleAction::new(&name, None)
                };
                action.set_enabled(*enabled);
                let cb = select.clone();
                let cmd = command.clone();
                action.connect_activate(move |_, _| cb(cmd.clone()));
                group.add_action(&action);
                let item = gio::MenuItem::new(
                    Some(&label.replace('_', "__")),
                    Some(&format!("{prefix}.{name}")),
                );
                if let Some(s) = shortcut {
                    item.set_attribute_value(
                        "accel",
                        Some(&menu::accelerator_text(*s).to_variant()),
                    );
                }
                section.append_item(&item);
            }
        }
    }
    root.append_section(None, &section);
    root
}

pub(crate) fn active() -> Option<gtk::Window> {
    gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|w| w.downcast::<gtk::Window>().ok())
        .find(|w| w.is_active())
}

pub(crate) fn context_menu(nodes: &[Node], at: Option<[i32; 2]>) -> Option<String> {
    let w = active()?;
    let parent = w.child()?;
    let group = gio::SimpleActionGroup::new();
    let pending = Rc::new(RefCell::new(None));
    let result = pending.clone();
    let wait = glib::MainLoop::new(None, false);
    let done = wait.clone();
    let model = build(nodes, &group, "popup", &move |cmd| {
        if let Command::App(key) = cmd {
            result.replace(Some(key));
        }
        done.quit();
    });
    let p = gtk::PopoverMenu::from_model(Some(&model));
    p.insert_action_group("popup", Some(&group));
    p.set_parent(&parent);
    p.set_has_arrow(false);
    let [x, y] = at.unwrap_or_else(|| {
        gtk::prelude::WidgetExt::display(&w)
            .default_seat()
            .and_then(|s| s.pointer())
            .and_then(|d| w.surface()?.device_position(&d))
            .map(|(x, y, _)| [x as i32, y as i32])
            .unwrap_or([0, 0])
    });
    p.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, 1)));
    let closed = wait.clone();
    p.connect_closed(move |_| closed.quit());
    p.popup();
    if p.is_visible() {
        wait.run();
    }
    p.popdown();
    p.unparent();
    pending.take()
}
