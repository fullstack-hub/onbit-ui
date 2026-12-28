use super::*;
use crate::tray::{Command, Entry, menu};
use onbit_core::media::Raster;

struct Tray {
    status: Retained<Obj>,
    config: TrayConfig,
    entries: Vec<Entry>,
    title: String,
    /// The application picture shown instead of the default symbol.
    picture: Option<Raster>,
}

/// Points, the height of the menu bar symbol.
const PICTURE_SIZE: f64 = 18.0;

thread_local! { static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) }; }

pub(super) unsafe fn install(config: TrayConfig, title: &str, target: Id) -> bool {
    let bar: Id = msg_send![class!(NSStatusBar), systemStatusBar];
    let status: Option<Retained<Obj>> = msg_send![bar,statusItemWithLength:-1.0_f64];
    let Some(status) = status else { return false };
    let button: Id = msg_send![&*status, button];
    if button.is_null() {
        let _: () = msg_send![bar,removeStatusItem:&*status];
        return false;
    }
    show_default(button, title);
    let _: () = msg_send![button,setToolTip:&*ns(title)];
    let menu: Retained<Obj> = msg_send![class!(NSMenu), new];
    let _: () = msg_send![&*menu,setAutoenablesItems:false];
    let _: () = msg_send![&*menu,setDelegate:target];
    let _: () = msg_send![&*status,setMenu:&*menu];
    let hidden = config.start_hidden && msg_send![&*status, isVisible];
    TRAY.with(|tray| {
        *tray.borrow_mut() = Some(Tray {
            status,
            config,
            entries: Vec::new(),
            title: title.to_owned(),
            picture: None,
        });
    });
    hidden
}

unsafe fn show_default(button: Id, title: &str) {
    let image = platform_symbol("display");
    if image.is_null() {
        let _: () = msg_send![button,setImage:null_mut::<Obj>()];
        let _: () = msg_send![button,setTitle:&*ns(title)];
    } else {
        let _: () = msg_send![image,setTemplate:true];
        let _: () = msg_send![button,setImage:image];
    }
}

/// Applies a changed `Application::tray_icon`.
pub(super) unsafe fn sync(picture: Option<Raster>) {
    TRAY.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(tray) = slot.as_mut().filter(|tray| tray.picture != picture) else {
            return;
        };
        let button: Id = msg_send![&*tray.status, button];
        if button.is_null() {
            return;
        }
        match picture.as_ref().and_then(|raster| images::image(raster)) {
            Some(image) => {
                let size = NSSize::new(PICTURE_SIZE, PICTURE_SIZE);
                let _: () = msg_send![&*image,setSize:size];
                let _: () = msg_send![button,setTitle:&*ns("")];
                let _: () = msg_send![button,setImage:&*image];
            }
            None => show_default(button, &tray.title),
        }
        tray.picture = picture;
    });
}

pub(super) fn installed() -> bool {
    TRAY.with(|tray| tray.borrow().is_some())
}

pub(super) unsafe fn available() -> bool {
    TRAY.with(|tray| {
        tray.borrow()
            .as_ref()
            .is_some_and(|tray| msg_send![&*tray.status, isVisible])
    })
}

pub(super) unsafe fn remove() {
    if let Some(tray) = TRAY.with(|slot| slot.borrow_mut().take()) {
        let bar: Id = msg_send![&*tray.status, statusBar];
        let _: () = msg_send![bar,removeStatusItem:&*tray.status];
    }
}

pub(super) unsafe fn update(native_menu: &Obj, target: &Target) {
    let config = TRAY.with(|slot| slot.borrow().as_ref().map(|tray| tray.config.clone()));
    let Some(config) = config else { return };
    let entries = HOST.with(|slot| {
        let host = slot.try_borrow().ok()?;
        Some(menu(&config, &*host.as_ref()?.app))
    });
    let Some(entries) = entries else { return };
    let _: () = msg_send![native_menu, removeAllItems];
    for (index, entry) in entries.iter().enumerate() {
        let item: Retained<Obj> = match entry {
            Entry::Separator => msg_send![class!(NSMenuItem), separatorItem],
            Entry::Item { label, command } => {
                let item: Id = msg_send![class!(NSMenuItem), alloc];
                let action = command.as_ref().map(|_| sel!(onbitTrayCommand:));
                let item: Id =
                    msg_send![item,initWithTitle:&*ns(label),action:action,keyEquivalent:&*ns("")];
                let item = Retained::from_raw(item).expect("NSMenuItem");
                let _: () = msg_send![&*item,setTarget:target];
                let _: () = msg_send![&*item,setTag:index as isize];
                let _: () = msg_send![&*item,setEnabled:command.is_some()];
                item
            }
        };
        let _: () = msg_send![native_menu,addItem:&*item];
    }
    TRAY.with(|slot| {
        if let Some(tray) = slot.borrow_mut().as_mut() {
            tray.entries = entries;
        }
    });
}

pub(super) unsafe fn activate(sender: &Obj) {
    let tag: isize = msg_send![sender, tag];
    let command = TRAY.with(
        |slot| match slot.borrow().as_ref()?.entries.get(tag as usize)? {
            Entry::Item { command, .. } => command.clone(),
            Entry::Separator => None,
        },
    );
    match command {
        Some(Command::Open) => reopen(),
        Some(Command::App(id)) => events::queue_tray_command(id),
        Some(Command::Quit) => {
            let app: Id = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app,terminate:sender];
        }
        None => {}
    }
}

pub(super) unsafe fn reopen() {
    let window = HOST.with(|slot| slot.try_borrow().ok()?.as_ref().map(|host| host.window));
    if let Some(window) = window {
        events::activate_window(window);
    }
}
