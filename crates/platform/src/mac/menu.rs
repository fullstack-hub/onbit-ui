//! The application menu bar and popup menus with NSMenu. AppKit shows the key
//! equivalents, enables the Edit commands from the first responder, keeps
//! popups on screen and provides keyboard and VoiceOver access.
use super::*;
use crate::menu::{self, Command, Desktop, Node, Role};
use objc2::rc::Retained;
use onbit_core::{MenuBar, Shortcut, ShortcutKey, StandardItem};
use std::cell::Cell;

define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    struct MenuTarget;
    impl MenuTarget {
        #[unsafe(method(onbitMenuCommand:))]
        fn bar_command(&self, sender: &Obj) {
            let Some(id) = (unsafe { chosen(sender) }) else {
                return;
            };
            let Some(root) = WINDOWS.with(Windows::root) else {
                return;
            };
            // Deliver after menu tracking, as the tray menu does.
            let work = Box::into_raw(Box::new((root, id)));
            events::schedule(work.cast(), deliver, false);
        }
        #[unsafe(method(onbitPopupCommand:))]
        fn popup_command(&self, sender: &Obj) {
            let id = unsafe { chosen(sender) };
            SELECTION.with(|slot| *slot.borrow_mut() = id);
        }
    }
);

thread_local! {
    static CURRENT: RefCell<Option<MenuBar>> = const { RefCell::new(None) };
    static SELECTION: RefCell<Option<String>> = const { RefCell::new(None) };
    static POPUP_OPEN: Cell<bool> = const { Cell::new(false) };
    // Menu items hold their target weakly.
    static TARGET: RefCell<Option<Retained<MenuTarget>>> = const { RefCell::new(None) };
}

fn target() -> Id {
    TARGET.with(|slot| {
        let mut slot = slot.borrow_mut();
        let target = slot.get_or_insert_with(|| {
            let mtm = MainThreadMarker::new().expect("AppKit main thread");
            unsafe { msg_send![MenuTarget::alloc(mtm), init] }
        });
        Retained::as_ptr(target).cast_mut().cast::<Obj>()
    })
}

unsafe fn chosen(sender: &Obj) -> Option<String> {
    let value: *const NSString = msg_send![sender, representedObject];
    value.as_ref().map(ToString::to_string)
}

extern "C" fn deliver(data: *mut std::ffi::c_void) {
    let work = unsafe { Box::from_raw(data.cast::<(WindowId, String)>()) };
    let retry = in_window(work.0, || {
        autoreleasepool(|_| {
            events::update(|host| {
                unsafe { host.commit_fields() };
                host.app.menu_command(&work.1);
                true
            })
        })
        .is_err()
    });
    if retry == Some(true) {
        events::schedule(Box::into_raw(work).cast(), deliver, true);
    }
}

/// Apply the root window's menu bar when it changes.
pub(super) unsafe fn sync(model: &dyn Application) {
    if !WINDOWS.with(|windows| windows.root() == Some(windows.current())) {
        return;
    }
    let next = model.menu_bar();
    if CURRENT.with(|current| *current.borrow() == next) {
        return;
    }
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    match &next {
        Some(model) => install(app, model),
        None => {
            clear_system_menus(app);
            super::standard_menu(app);
        }
    }
    CURRENT.with(|current| *current.borrow_mut() = next);
}

unsafe fn install(app: Id, model: &MenuBar) {
    let bar: Retained<Obj> = msg_send![class!(NSMenu), new];
    // AppKit fills these two menus. Forget those of the previous bar.
    clear_system_menus(app);
    let mut windows_menu = false;
    for titled in menu::bar(model, Desktop::Mac) {
        let item: Retained<Obj> = msg_send![class!(NSMenuItem), new];
        let _: () = msg_send![&*item,setTitle:&*ns(&titled.title)];
        // The first responder enables the entries of the Edit menu.
        let child = build(
            &titled.title,
            &titled.children,
            titled.edit,
            sel!(onbitMenuCommand:),
        );
        let _: () = msg_send![&*item,setSubmenu:&*child];
        let _: () = msg_send![&*bar,addItem:&*item];
        if !windows_menu && arranges_windows(&titled.children) {
            windows_menu = true;
            let _: () = msg_send![app,setWindowsMenu:&*child];
        }
    }
    let _: () = msg_send![app,setMainMenu:&*bar];
}

pub(super) unsafe fn clear_system_menus(app: Id) {
    let _: () = msg_send![app,setWindowsMenu:null_mut::<Obj>()];
    let _: () = msg_send![app,setServicesMenu:null_mut::<Obj>()];
}

fn arranges_windows(nodes: &[Node]) -> bool {
    use StandardItem::{BringAllToFront, Minimize, Zoom};
    nodes.iter().any(|node| {
        matches!(
            node,
            Node::Item {
                command: Command::Standard(Minimize | Zoom | BringAllToFront),
                ..
            }
        )
    })
}

unsafe fn build(title: &str, nodes: &[Node], automatic: bool, action: Sel) -> Retained<Obj> {
    let alloc: Id = msg_send![class!(NSMenu), alloc];
    let native: Id = msg_send![alloc,initWithTitle:&*ns(title)];
    let native = Retained::from_raw(native).expect("NSMenu");
    // AppKit enables standard entries from the key window and first responder.
    let automatic = automatic
        || nodes.iter().any(|node| {
            matches!(
                node,
                Node::Item {
                    command: Command::Standard(_),
                    ..
                }
            )
        });
    let _: () = msg_send![&*native,setAutoenablesItems:automatic];
    for node in nodes {
        let item: Retained<Obj> = match node {
            Node::Separator => msg_send![class!(NSMenuItem), separatorItem],
            Node::Submenu {
                label,
                enabled,
                children,
            } => {
                let item: Retained<Obj> = msg_send![class!(NSMenuItem), new];
                let _: () = msg_send![&*item,setTitle:&*ns(label)];
                let child = build(label, children, false, action);
                let _: () = msg_send![&*item,setSubmenu:&*child];
                // An automatically enabled menu enables a submenu that has an action.
                if !*enabled {
                    let _: () = msg_send![&*item,setAction:None::<Sel>];
                }
                let _: () = msg_send![&*item,setEnabled:*enabled];
                item
            }
            Node::Item {
                label,
                enabled,
                checked,
                shortcut,
                command,
            } => {
                let item: Retained<Obj> = msg_send![class!(NSMenuItem), new];
                let _: () = msg_send![&*item,setTitle:&*ns(label)];
                if let Some(shortcut) = shortcut {
                    set_key(&item, *shortcut);
                }
                if *checked == Some(true) {
                    let _: () = msg_send![&*item,setState:1_isize];
                }
                match command {
                    // No target: the first responder or the application acts.
                    Command::System(role) => {
                        let _: () = msg_send![&*item,setAction:selector(*role)];
                    }
                    Command::Standard(StandardItem::Services) => {
                        let services: Retained<Obj> = msg_send![class!(NSMenu), new];
                        let _: () = msg_send![&*item,setSubmenu:&*services];
                        if *enabled {
                            let app: Id = msg_send![class!(NSApplication), sharedApplication];
                            let _: () = msg_send![app,setServicesMenu:&*services];
                        } else {
                            let _: () = msg_send![&*item,setAction:None::<Sel>];
                        }
                    }
                    Command::Standard(role) => {
                        if shortcut.is_none() {
                            set_usual_key(&item, *role);
                        }
                        // An item without an action stays disabled.
                        if *enabled {
                            let _: () = msg_send![&*item,setAction:standard_selector(*role)];
                        }
                    }
                    Command::App(id) => {
                        // An automatically enabled menu disables an item without an action.
                        if *enabled {
                            let _: () = msg_send![&*item,setAction:action];
                            let _: () = msg_send![&*item,setTarget:target()];
                            let _: () = msg_send![&*item,setRepresentedObject:&*ns(id)];
                        }
                    }
                }
                let _: () = msg_send![&*item,setEnabled:*enabled];
                item
            }
        };
        let _: () = msg_send![&*native,addItem:&*item];
    }
    native
}

fn selector(role: Role) -> Sel {
    match role {
        Role::Hide => sel!(hide:),
        Role::HideOthers => sel!(hideOtherApplications:),
        Role::ShowAll => sel!(unhideAllApplications:),
        Role::Quit => sel!(terminate:),
        Role::Undo => sel!(undo:),
        Role::Redo => sel!(redo:),
        Role::Cut => sel!(cut:),
        Role::Copy => sel!(copy:),
        Role::Paste => sel!(paste:),
        Role::SelectAll => sel!(selectAll:),
    }
}

fn standard_selector(item: StandardItem) -> Option<Sel> {
    match item {
        StandardItem::About => Some(sel!(orderFrontStandardAboutPanel:)),
        StandardItem::Services => None,
        StandardItem::Close => Some(sel!(performClose:)),
        StandardItem::Minimize => Some(sel!(performMiniaturize:)),
        StandardItem::Zoom => Some(sel!(performZoom:)),
        StandardItem::BringAllToFront => Some(sel!(arrangeInFront:)),
        StandardItem::Fullscreen => Some(sel!(toggleFullScreen:)),
    }
}

/// Command+W, Command+M and Control+Command+F.
unsafe fn set_usual_key(item: &Obj, role: StandardItem) {
    let (key, mask) = match role {
        StandardItem::Close => ("w", 1_usize << 20),
        StandardItem::Minimize => ("m", 1 << 20),
        StandardItem::Fullscreen => ("f", 1 << 18 | 1 << 20),
        _ => return,
    };
    let _: () = msg_send![item,setKeyEquivalent:&*ns(key)];
    let _: () = msg_send![item,setKeyEquivalentModifierMask:mask];
}

unsafe fn set_key(item: &Obj, shortcut: Shortcut) {
    let key = match shortcut.key {
        ShortcutKey::Character(c) => c,
        // NSF1FunctionKey and its successors.
        ShortcutKey::Function(n) => {
            char::from_u32(0xF704 + u32::from(n) - 1).expect("function key")
        }
    };
    let mut mask = 0_usize;
    for (on, flag) in [
        (shortcut.shift, 1 << 17),
        (shortcut.alt, 1 << 19),
        (shortcut.primary, 1 << 20),
    ] {
        if on {
            mask |= flag;
        }
    }
    let _: () = msg_send![item,setKeyEquivalent:&*ns(&key.to_string())];
    let _: () = msg_send![item,setKeyEquivalentModifierMask:mask];
}

pub(crate) fn context_menu(nodes: &[Node], at: Option<[i32; 2]>) -> Option<String> {
    MainThreadMarker::new()?;
    if POPUP_OPEN.replace(true) {
        return None;
    }
    SELECTION.with(|slot| slot.borrow_mut().take());
    autoreleasepool(|_| unsafe {
        let native = build("", nodes, false, sel!(onbitPopupCommand:));
        // Without a view, the menu would take the theme of the system.
        if let Some(window) = NATIVE_WINDOW.with(|slot| slot.borrow().clone()) {
            wear(&native, &window);
        }
        let (view, point) = match at {
            Some(at) => anchor(at)?,
            None => (null_mut(), msg_send![class!(NSEvent), mouseLocation]),
        };
        let _: bool = msg_send![&*native,popUpMenuPositioningItem:null_mut::<Obj>(),atLocation:point,inView:view];
        Some(())
    });
    POPUP_OPEN.set(false);
    SELECTION.with(|slot| slot.borrow_mut().take())
}

/// Show a menu in the theme of the window that opens it.
unsafe fn wear(menu: &Obj, window: &Obj) {
    let appearance: Id = msg_send![window, effectiveAppearance];
    let _: () = msg_send![menu, setAppearance: appearance];
}

/// A point of the calling window's content in its view's coordinates.
unsafe fn anchor([x, y]: [i32; 2]) -> Option<(Id, NSPoint)> {
    WINDOWS.with(Windows::root)?;
    let window = NATIVE_WINDOW.with(|slot| slot.borrow().clone())?;
    let view: Id = msg_send![&*window, contentView];
    if view.is_null() {
        return None;
    }
    let bounds: NSRect = msg_send![view, bounds];
    let flipped: bool = msg_send![view, isFlipped];
    let y = f64::from(y);
    let y = if flipped { y } else { bounds.size.height - y };
    Some((view, NSPoint::new(f64::from(x), y)))
}

#[test]
fn a_menu_wears_the_theme_of_its_window() {
    autoreleasepool(|_| unsafe {
        for name in ["NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"] {
            let menu: Retained<Obj> = msg_send![class!(NSMenu), new];
            let view: Retained<Obj> = msg_send![class!(NSView), new];
            let chosen: Id = msg_send![class!(NSAppearance), appearanceNamed: &*ns(name)];
            let _: () = msg_send![&*view, setAppearance: chosen];
            wear(&menu, &view);
            let worn: Id = msg_send![&*menu, appearance];
            let worn: Retained<NSString> = msg_send![worn, name];
            assert_eq!(worn.to_string(), name);
        }
    });
}
