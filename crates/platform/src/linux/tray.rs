use super::*;
use crate::tray::{Command, Entry, menu};
use std::collections::VecDeque;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_status_icon_new_from_icon_name(name: Str) -> Ptr;
    fn gtk_status_icon_set_tooltip_text(icon: Ptr, text: Str);
    fn gtk_status_icon_set_title(icon: Ptr, title: Str);
    fn gtk_status_icon_is_embedded(icon: Ptr) -> i32;
    fn gtk_status_icon_position_menu(
        menu: Ptr,
        x: *mut i32,
        y: *mut i32,
        push_in: *mut i32,
        data: Ptr,
    );
    fn gtk_menu_new() -> Ptr;
    fn gtk_menu_item_new_with_label(label: Str) -> Ptr;
    fn gtk_separator_menu_item_new() -> Ptr;
    fn gtk_menu_shell_append(menu: Ptr, child: Ptr);
    fn gtk_menu_popup(
        menu: Ptr,
        parent: Ptr,
        item: Ptr,
        position: unsafe extern "C" fn(Ptr, *mut i32, *mut i32, *mut i32, Ptr),
        data: Ptr,
        button: u32,
        timestamp: u32,
    );
    fn gtk_widget_set_sensitive(widget: Ptr, sensitive: i32);
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
    fn gtk_widget_hide(widget: Ptr);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_ref_sink(object: Ptr) -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_source_remove(source: u32) -> i32;
}

struct Tray {
    icon: Ptr,
    window: Ptr,
    config: TrayConfig,
    startup_timer: u32,
    command_timer: u32,
    commands: VecDeque<Command>,
    embedded: bool,
    popup: Ptr,
}

thread_local! { static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) }; }

pub(super) unsafe fn install(window: Ptr, config: TrayConfig, title: &str) -> bool {
    let icon = gtk_status_icon_new_from_icon_name(c"video-display".as_ptr());
    if icon.is_null() {
        return false;
    }
    let title = c(title);
    let owner = WINDOWS.with(Windows::current).0 as Ptr;
    gtk_status_icon_set_title(icon, title.as_ptr());
    gtk_status_icon_set_tooltip_text(icon, title.as_ptr());
    for (object, signal, callback) in [
        (icon, c"activate", activate as *const c_void),
        (icon, c"popup-menu", popup as *const c_void),
        (
            icon,
            c"notify::embedded",
            embedding_changed as *const c_void,
        ),
        (window, c"delete-event", on_close as *const c_void),
    ] {
        g_signal_connect_data(object, signal.as_ptr(), callback, owner, null_mut(), 0);
    }
    let embedded = gtk_status_icon_is_embedded(icon) != 0;
    // XEmbed may finish after the GTK main loop starts. Bound the wait so a
    // desktop without an XEmbed panel always gets a visible window.
    let startup_timer = if config.start_hidden && !embedded {
        g_timeout_add(350, startup_fallback, null_mut())
    } else {
        0
    };
    let hidden = config.start_hidden && (embedded || startup_timer != 0);
    TRAY.with(|slot| {
        *slot.borrow_mut() = Some(Tray {
            icon,
            window,
            config,
            startup_timer,
            command_timer: 0,
            commands: VecDeque::new(),
            embedded,
            popup: null_mut(),
        });
    });
    hidden
}

pub(super) unsafe fn remove() {
    if let Some(tray) = TRAY.with(|slot| slot.borrow_mut().take()) {
        for source in [tray.startup_timer, tray.command_timer] {
            if source != 0 {
                g_source_remove(source);
            }
        }
        if !tray.popup.is_null() {
            gtk_widget_destroy(tray.popup);
            g_object_unref(tray.popup);
        }
        g_object_unref(tray.icon);
    }
}

unsafe extern "C" fn startup_fallback(_: Ptr) -> i32 {
    let window = TRAY.with(|slot| {
        let mut tray = slot.borrow_mut();
        let tray = tray.as_mut()?;
        tray.startup_timer = 0;
        (!tray.embedded).then_some(tray.window)
    });
    if let Some(window) = window {
        restore_if_hidden(window);
    }
    0
}

unsafe extern "C" fn embedding_changed(icon: Ptr, _: Ptr, _: Ptr) {
    let embedded = gtk_status_icon_is_embedded(icon) != 0;
    let restore = TRAY.with(|slot| {
        let mut tray = slot.borrow_mut();
        let tray = tray.as_mut()?;
        let old = std::mem::replace(&mut tray.embedded, embedded);
        if embedded && tray.startup_timer != 0 {
            g_source_remove(std::mem::take(&mut tray.startup_timer));
        }
        (old && !embedded).then_some(tray.window)
    });
    if let Some(window) = restore {
        restore_if_hidden(window);
    }
}

unsafe fn restore_if_hidden(window: Ptr) {
    if gtk_widget_get_visible(window) == 0 {
        events::activate_window(window);
    }
}

unsafe extern "C" fn on_close(window: Ptr, _: Ptr, _: Ptr) -> i32 {
    let can_hide = TRAY.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|tray| gtk_status_icon_is_embedded(tray.icon) != 0)
    });
    if can_hide {
        gtk_widget_hide(window);
    }
    i32::from(can_hide)
}

unsafe extern "C" fn activate(_: Ptr, _: Ptr) {
    let window = TRAY.with(|slot| slot.borrow().as_ref().map(|tray| tray.window));
    if let Some(window) = window {
        events::activate_window(window);
    }
}

const MENU_COMMAND: &CStr = c"onbit-tray-command";

unsafe extern "C" fn popup(icon: Ptr, button: u32, timestamp: u32, data: Ptr) {
    in_window(WindowId(data as usize), || {
        popup_for_window(icon, button, timestamp, data)
    });
}

unsafe fn popup_for_window(icon: Ptr, button: u32, timestamp: u32, data: Ptr) {
    let Some(config) = TRAY.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|tray| tray.popup.is_null())
            .map(|tray| tray.config.clone())
    }) else {
        return;
    };
    let Some(entries) = HOST.with(|slot| {
        let host = slot.try_borrow().ok()?;
        Some(menu(&config, &*host.as_ref()?.model))
    }) else {
        return;
    };
    let native = g_object_ref_sink(gtk_menu_new());
    TRAY.with(|slot| slot.borrow_mut().as_mut().unwrap().popup = native);
    for entry in entries {
        let item = match entry {
            Entry::Separator => gtk_separator_menu_item_new(),
            Entry::Item { label, command } => {
                let item = gtk_menu_item_new_with_label(c(&label).as_ptr());
                if let Some(command) = command {
                    g_object_set_data_full(
                        item,
                        MENU_COMMAND.as_ptr(),
                        Box::into_raw(Box::new(command)).cast(),
                        free_command,
                    );
                    g_signal_connect_data(
                        item,
                        c"activate".as_ptr(),
                        queue_command as *const c_void,
                        data,
                        null_mut(),
                        0,
                    );
                } else {
                    gtk_widget_set_sensitive(item, 0);
                }
                item
            }
        };
        gtk_menu_shell_append(native, item);
    }
    g_signal_connect_data(
        native,
        c"selection-done".as_ptr(),
        popup_done as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    gtk_widget_show_all(native);
    gtk_menu_popup(
        native,
        null_mut(),
        null_mut(),
        gtk_status_icon_position_menu,
        icon,
        button,
        timestamp,
    );
}

unsafe extern "C" fn popup_done(menu: Ptr, _: Ptr) {
    let owned = TRAY.with(|slot| {
        let mut tray = slot.borrow_mut();
        if let Some(tray) = tray.as_mut().filter(|tray| tray.popup == menu) {
            tray.popup = null_mut();
            true
        } else {
            false
        }
    });
    if owned {
        gtk_widget_destroy(menu);
        g_object_unref(menu);
    }
}

unsafe extern "C" fn free_command(data: Ptr) {
    drop(Box::from_raw(data.cast::<Command>()));
}

unsafe extern "C" fn queue_command(item: Ptr, owner: Ptr) {
    let data = g_object_get_data(item, MENU_COMMAND.as_ptr());
    let command = &*data.cast::<Command>();
    TRAY.with(|slot| {
        if let Some(tray) = slot.borrow_mut().as_mut() {
            tray.commands.push_back(command.clone());
            if tray.command_timer == 0 {
                // Let GTK close the menu before callbacks can launch a dialog or quit.
                tray.command_timer = g_timeout_add(16, deliver_command, owner);
            }
        }
    });
}

unsafe extern "C" fn deliver_command(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || deliver_window_command()).unwrap_or(0)
}

unsafe fn deliver_window_command() -> i32 {
    // A modal dialog may run a nested main loop while an app callback is active.
    if HOST.with(|slot| slot.try_borrow_mut().is_err()) {
        return 1;
    }
    let next = TRAY.with(|slot| {
        let mut tray = slot.borrow_mut();
        let tray = tray.as_mut()?;
        let command = tray.commands.pop_front()?;
        Some((tray.window, command))
    });
    if let Some((window, command)) = next {
        match command {
            Command::Open => events::activate_window(window),
            Command::App(id) => HOST.with(|slot| {
                if let Some(host) = slot.borrow_mut().as_mut() {
                    host.commit_fields();
                    host.model.tray_command(&id);
                    host.render();
                }
            }),
            Command::Quit => {
                gtk_widget_destroy(window);
                return 0;
            }
        }
    }
    TRAY.with(|slot| {
        let mut tray = slot.borrow_mut();
        if let Some(tray) = tray.as_mut() {
            if !tray.commands.is_empty() {
                return 1;
            }
            tray.command_timer = 0;
        }
        0
    })
}
