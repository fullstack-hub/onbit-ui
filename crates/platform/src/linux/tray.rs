#![allow(unsafe_op_in_unsafe_fn)]
//! StatusNotifierItem and DBusMenu. The service thread owns only snapshots.
//! Commands always return to the GTK thread before touching the application.
use super::*;
use crate::tray::{
    Command, Entry,
    panel::{Snapshot, argb, bar_dark},
};
use ksni::{
    MenuItem,
    blocking::{Handle, TrayMethods},
    menu::StandardItem,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[cfg_attr(feature = "gtk4", link(name = "gtk-4"))]
#[cfg_attr(not(feature = "gtk4"), link(name = "gtk-3"))]
unsafe extern "C" {
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
    #[cfg(not(feature = "gtk4"))]
    fn gtk_widget_hide(widget: Ptr);
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_connect_object(
        instance: Ptr,
        signal: Str,
        callback: *const c_void,
        object: Ptr,
        flags: u32,
    ) -> usize;
}

struct Item {
    owner: usize,
    snapshot: Snapshot,
    commands: mpsc::Sender<Event>,
    available: Arc<AtomicBool>,
}

enum Event {
    Command(Command),
    Lost,
}

impl Item {
    fn send(&self, event: Event) {
        if self.commands.send(event).is_ok() {
            // GLib accepts sources from other threads.
            unsafe {
                g_timeout_add(1, deliver, self.owner as Ptr);
            }
        }
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| self.snapshot.title.clone())
    }
    fn title(&self) -> String {
        self.snapshot.title.clone()
    }
    fn icon_name(&self) -> String {
        if self.snapshot.icon.is_some() {
            String::new()
        } else {
            "video-display".into()
        }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.snapshot
            .icon
            .iter()
            .map(|icon| {
                let (width, height) = icon.dimensions();
                ksni::Icon {
                    width: width as i32,
                    height: height as i32,
                    data: argb(icon),
                }
            })
            .collect()
    }
    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        self.send(Event::Command(Command::Open));
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        self.snapshot
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Separator => MenuItem::Separator,
                Entry::Item { label, command } => {
                    let command = command.clone();
                    StandardItem {
                        label: label.replace('_', "__"),
                        enabled: command.is_some(),
                        activate: Box::new(move |item: &mut Self, _| {
                            if let Some(command) = &command {
                                item.send(Event::Command(command.clone()));
                            }
                        }),
                        ..Default::default()
                    }
                    .into()
                }
            })
            .collect()
    }
    fn tray_unavailable(&self, _: ksni::Error) -> bool {
        self.available.store(false, Ordering::Release);
        self.send(Event::Lost);
        true
    }
    fn tray_available(&self) {
        self.available.store(true, Ordering::Release);
    }
}

struct Tray {
    window: Ptr,
    config: TrayConfig,
    handle: Handle<Item>,
    available: Arc<AtomicBool>,
    snapshot: Snapshot,
    events: mpsc::Receiver<Event>,
    dark: Option<bool>,
}

thread_local! { static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) }; }

unsafe fn panel_color(window: Ptr) -> Option<bool> {
    let mut name: Ptr = null_mut();
    let mut prefer_dark = 0i32;
    g_object_get(
        gtk_widget_get_settings(window),
        c"gtk-theme-name".as_ptr(),
        &mut name,
        c"gtk-application-prefer-dark-theme".as_ptr(),
        &mut prefer_dark,
        null_mut::<c_void>(),
    );
    let dark = prefer_dark != 0
        || (!name.is_null()
            && CStr::from_ptr(name.cast())
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("dark"));
    g_free(name);
    bar_dark(
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        dark,
    )
}

pub(super) unsafe fn install(window: Ptr, config: TrayConfig) -> bool {
    let dark = panel_color(window);
    let Some(snapshot) = HOST.with(|slot| {
        let slot = slot.borrow();
        Some(Snapshot::read(&config, &*slot.as_ref()?.model, dark))
    }) else {
        return false;
    };
    let (commands, events) = mpsc::channel();
    let available = Arc::new(AtomicBool::new(true));
    let item = Item {
        owner: WINDOWS.with(Windows::current).0,
        snapshot: snapshot.clone(),
        commands,
        available: available.clone(),
    };
    // Default ksni registration fails if either watcher or host is absent.
    let Ok(handle) = item.spawn() else {
        return false;
    };
    let hidden = config.start_hidden && available.load(Ordering::Acquire) && !handle.is_stopped();
    TRAY.with(|slot| {
        *slot.borrow_mut() = Some(Tray {
            window,
            config,
            handle,
            available,
            snapshot,
            events,
            dark,
        })
    });
    #[cfg(not(feature = "gtk4"))]
    g_signal_connect_data(
        window,
        c"delete-event".as_ptr(),
        on_close as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    for signal in [
        c"notify::gtk-theme-name",
        c"notify::gtk-application-prefer-dark-theme",
    ] {
        g_signal_connect_object(
            gtk_widget_get_settings(window),
            signal.as_ptr(),
            theme_changed as *const c_void,
            window,
            0,
        );
    }
    hidden
}

unsafe extern "C" fn theme_changed(_: Ptr, _: Ptr, window: Ptr) {
    let Some(id) = WINDOWS.with(|windows| windows.id_for_native(window as usize)) else {
        return;
    };
    let color = panel_color(window);
    TRAY.with(|slot| {
        if let Some(tray) = slot.borrow_mut().as_mut().filter(|t| t.window == window) {
            tray.dark = color;
        }
    });
    in_window(id, || {
        HOST.with(|slot| {
            if let Ok(slot) = slot.try_borrow()
                && let Some(host) = slot.as_ref()
            {
                sync(window, &*host.model);
            }
        })
    });
}

pub(super) unsafe fn sync(window: Ptr, app: &dyn Application) {
    TRAY.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(tray) = slot.as_mut().filter(|t| t.window == window) else {
            return;
        };
        let next = Snapshot::read(&tray.config, app, tray.dark);
        if next != tray.snapshot {
            tray.snapshot = next.clone();
            tray.handle.update(move |item| item.snapshot = next);
        }
    });
}

pub(super) unsafe fn remove() {
    if let Some(tray) = TRAY.with(|slot| slot.borrow_mut().take()) {
        tray.handle.shutdown().wait();
    }
}

pub(super) fn can_hide(window: Ptr) -> bool {
    TRAY.with(|slot| {
        slot.borrow().as_ref().is_some_and(|tray| {
            tray.window == window
                && tray.available.load(Ordering::Acquire)
                && !tray.handle.is_stopped()
        })
    })
}

#[cfg(not(feature = "gtk4"))]
unsafe extern "C" fn on_close(window: Ptr, _: Ptr, _: Ptr) -> i32 {
    let can_hide = can_hide(window);
    if can_hide {
        gtk_widget_hide(window);
    }
    i32::from(can_hide)
}

unsafe extern "C" fn deliver(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        // A modal dialog may enter a nested loop during an application callback.
        if HOST.with(|slot| slot.try_borrow_mut().is_err()) {
            return 1;
        }
        let next = TRAY.with(|slot| {
            let slot = slot.borrow();
            let tray = slot.as_ref()?;
            Some((tray.window, tray.events.try_recv().ok()?))
        });
        if let Some((window, event)) = next {
            match event {
                Event::Lost => {
                    if gtk_widget_get_visible(window) == 0 {
                        events::activate_window(window);
                    }
                }
                Event::Command(Command::Open) => events::activate_window(window),
                Event::Command(Command::Quit) => gtk_widget_destroy(window),
                Event::Command(Command::App(id)) => HOST.with(|slot| {
                    if let Some(host) = slot.borrow_mut().as_mut() {
                        host.commit_fields();
                        host.model.tray_command(&id);
                        host.render();
                    }
                }),
            }
        }
        0
    })
    .unwrap_or(0)
}
