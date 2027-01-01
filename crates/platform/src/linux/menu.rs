//! The root window's GtkMenuBar and popup GtkMenus. GTK keeps them on screen
//! and provides keyboard and screen reader access.
use super::*;
use crate::menu::{self, Command, Desktop, Node, Role, Titled};
use onbit_core::{MenuBar, Shortcut, ShortcutKey, StandardItem};
use std::cell::{Cell, RefCell};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_menu_bar_new() -> Ptr;
    fn gtk_menu_new() -> Ptr;
    fn gtk_menu_item_get_submenu(item: Ptr) -> Ptr;
    fn gtk_menu_item_new_with_label(label: Str) -> Ptr;
    fn gtk_check_menu_item_new_with_label(label: Str) -> Ptr;
    fn gtk_check_menu_item_set_active(item: Ptr, active: i32);
    fn gtk_separator_menu_item_new() -> Ptr;
    fn gtk_menu_shell_append(shell: Ptr, child: Ptr);
    fn gtk_menu_item_set_submenu(item: Ptr, menu: Ptr);
    fn gtk_menu_popup_at_pointer(menu: Ptr, event: Ptr);
    fn gtk_menu_popup_at_rect(
        menu: Ptr,
        window: Ptr,
        rect: *const [i32; 4],
        rect_anchor: i32,
        menu_anchor: i32,
        event: Ptr,
    );
    fn gtk_menu_popdown(menu: Ptr);
    fn gtk_accel_label_set_accel(label: Ptr, key: u32, modifiers: u32);
    fn gtk_box_new(orientation: i32, spacing: i32) -> Ptr;
    fn gtk_box_pack_start(container: Ptr, child: Ptr, expand: i32, fill: i32, padding: u32);
    fn gtk_box_reorder_child(container: Ptr, child: Ptr, position: i32);
    fn gtk_bin_get_child(bin: Ptr) -> Ptr;
    fn gtk_widget_set_sensitive(widget: Ptr, sensitive: i32);
    fn gtk_widget_set_visible(widget: Ptr, visible: i32);
    fn gtk_widget_set_no_show_all(widget: Ptr, value: i32);
    fn gtk_widget_show_all(widget: Ptr);
    fn gtk_widget_get_mapped(widget: Ptr) -> i32;
    fn gtk_widget_get_window(widget: Ptr) -> Ptr;
    fn gtk_widget_get_preferred_height(widget: Ptr, minimum: *mut i32, natural: *mut i32);
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_window_get_size(window: Ptr, width: *mut i32, height: *mut i32);
    fn gtk_window_get_default_size(window: Ptr, width: *mut i32, height: *mut i32);
    fn gtk_window_set_default_size(window: Ptr, width: i32, height: i32);
    fn gtk_window_resize(window: Ptr, width: i32, height: i32);
    fn gtk_window_is_maximized(window: Ptr) -> i32;
    fn gtk_window_maximize(window: Ptr);
    fn gtk_window_unmaximize(window: Ptr);
    fn gtk_window_iconify(window: Ptr);
    fn gtk_window_fullscreen(window: Ptr);
    fn gtk_window_close(window: Ptr);
    fn gtk_entry_im_context_filter_keypress(entry: Ptr, event: Ptr) -> i32;
    fn gtk_text_view_im_context_filter_keypress(view: Ptr, event: Ptr) -> i32;
    fn gtk_editable_select_region(editable: Ptr, start: i32, end: i32);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_display_get_default() -> Ptr;
    fn gdk_keymap_get_for_display(display: Ptr) -> Ptr;
    fn gdk_keymap_translate_keyboard_state(
        keymap: Ptr,
        hardware: u32,
        state: u32,
        group: i32,
        keyval: *mut u32,
        effective_group: *mut i32,
        level: *mut i32,
        consumed: *mut u32,
    ) -> i32;
    fn gdk_event_get_keycode(event: Ptr, keycode: *mut u16) -> i32;
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
    fn gdk_event_free(event: Ptr);
    fn gdk_keyval_to_unicode(keyval: u32) -> u32;
    fn gdk_unicode_to_keyval(character: u32) -> u32;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_main_loop_new(context: Ptr, running: i32) -> Ptr;
    fn g_main_loop_run(main_loop: Ptr);
    fn g_main_loop_quit(main_loop: Ptr);
    fn g_main_loop_unref(main_loop: Ptr);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_handler_disconnect(instance: Ptr, handler: u64);
    fn g_object_ref_sink(object: Ptr) -> Ptr;
    fn g_type_from_name(name: Str) -> usize;
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
    fn g_signal_emit_by_name(instance: Ptr, signal: Str, ...);
}

const SHIFT: u32 = 1;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
// Mod4, Super and Meta.
const OTHER: u32 = 1 << 6 | 1 << 26 | 1 << 28;
const F1: u32 = 0xffbe;
const COMMAND: &CStr = c"onbit-menu-command";

#[derive(Default)]
struct State {
    window: usize,
    column: usize,
    bar: usize,
    fullscreen: bool,
    model: Option<MenuBar>,
    menus: Vec<Titled>,
    /// The application keeps the shortcuts and hides the bar.
    hidden: bool,
}

struct Entry {
    command: Command,
    checkable: bool,
}

thread_local! {
    // Only the root window has a bar.
    static STATE: RefCell<State> = RefCell::default();
    static POPUP_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Record the window that shows the menu bar and takes its shortcuts.
pub(super) fn register(window: Ptr) {
    let root = WINDOWS.with(|windows| windows.root() == Some(windows.current()));
    if root && crate::frame::popup().is_none() {
        STATE.set(State {
            window: window as usize,
            ..Default::default()
        });
    }
}

/// Put the content in the window. The root window gets a box, so that a bar
/// can be added later without reparenting the content.
pub(super) unsafe fn contain(window: Ptr, content: Ptr) {
    if !contains(window) {
        gtk_container_add(window, content);
        return;
    }
    let column = gtk_box_new(1, 0);
    gtk_container_add(window, column);
    gtk_box_pack_start(column, content, 1, 1, 0);
    STATE.with_borrow_mut(|state| state.column = column as usize);
}

pub(super) fn contains(window: Ptr) -> bool {
    STATE.with_borrow(|state| state.window == window as usize)
}

/// The height the bar takes above the content.
pub(super) unsafe fn height(window: Ptr) -> i32 {
    let bar = STATE.with_borrow(|state| {
        (state.window == window as usize && !state.fullscreen).then_some(state.bar)
    });
    bar.map_or(0, |bar| natural_height(bar as Ptr))
}

unsafe fn natural_height(bar: Ptr) -> i32 {
    let (mut minimum, mut natural) = (0, 0);
    if !bar.is_null() {
        gtk_widget_get_preferred_height(bar, &mut minimum, &mut natural);
    }
    natural
}

/// Connected after the handlers that offer keys to the application.
pub(super) unsafe fn listen(window: Ptr) {
    if !contains(window) {
        return;
    }
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    for (signal, callback) in [
        (c"key-press-event", key_press as *const c_void),
        (c"window-state-event", window_state as *const c_void),
    ] {
        g_signal_connect_data(window, signal.as_ptr(), callback, id, null_mut(), 0);
    }
}

/// Apply the root window's menu bar when it changes. Windows with content in
/// the title bar have no place for one and keep only its shortcuts.
pub(super) unsafe fn sync(window: Ptr, model: &dyn Application) {
    if !contains(window) {
        return;
    }
    let next = model.menu_bar();
    let hidden = !model.menu_bar_visible();
    if STATE.with_borrow(|state| state.model == next && state.hidden == hidden) {
        return;
    }
    let menus = next
        .as_ref()
        .map(|model| menu::bar(model, Desktop::Linux))
        .unwrap_or_default();
    let (column, old, fullscreen) = STATE.with_borrow_mut(|state| {
        state.model = next;
        state.menus = menus.clone();
        state.hidden = hidden;
        let old = std::mem::take(&mut state.bar);
        (state.column as Ptr, old as Ptr, state.fullscreen)
    });
    if column.is_null() {
        return;
    }
    let before = natural_height(old);
    if !old.is_null() {
        gtk_widget_destroy(old);
    }
    let mut bar = null_mut();
    if !menus.is_empty() && !hidden {
        bar = gtk_menu_bar_new();
        for titled in &menus {
            let item = gtk_menu_item_new_with_label(c(&titled.title).as_ptr());
            let child = gtk_menu_new();
            fill(child, &titled.children, &mut bar_item);
            gtk_menu_item_set_submenu(item, child);
            gtk_menu_shell_append(bar, item);
        }
        for item in super::scroll::children(bar, null_mut()) {
            let submenu = gtk_menu_item_get_submenu(item);
            if !submenu.is_null() {
                chrome_theme::dress_menu(submenu, window);
            }
        }
        gtk_box_pack_start(column, bar, 0, 0, 0);
        gtk_box_reorder_child(column, bar, 0);
        gtk_widget_show_all(bar);
        // Showing the window again must not reveal a bar hidden by fullscreen.
        gtk_widget_set_no_show_all(bar, 1);
        gtk_widget_set_visible(bar, i32::from(!fullscreen));
    }
    STATE.with_borrow_mut(|state| state.bar = bar as usize);
    let delta = natural_height(bar) - before;
    if delta != 0 && !fullscreen {
        resize(window, delta);
    }
}

/// Keep the content's size.
unsafe fn resize(window: Ptr, delta: i32) {
    let (mut width, mut height) = (0, 0);
    if gtk_widget_get_mapped(window) == 0 {
        gtk_window_get_default_size(window, &mut width, &mut height);
        if height > 0 {
            gtk_window_set_default_size(window, width, height + delta);
        }
    } else if gtk_window_is_maximized(window) == 0 {
        gtk_window_get_size(window, &mut width, &mut height);
        gtk_window_resize(window, width, (height + delta).max(1));
    }
}

/// Append the nodes, letting `connect` attach each command's signal.
unsafe fn fill(shell: Ptr, nodes: &[Node], connect: &mut dyn FnMut(Ptr, &Command, bool)) {
    for node in nodes {
        let item = match node {
            Node::Separator => gtk_separator_menu_item_new(),
            Node::Submenu {
                label,
                enabled,
                children,
            } => {
                let item = gtk_menu_item_new_with_label(c(label).as_ptr());
                let child = gtk_menu_new();
                fill(child, children, connect);
                gtk_menu_item_set_submenu(item, child);
                gtk_widget_set_sensitive(item, i32::from(*enabled));
                item
            }
            Node::Item {
                label,
                enabled,
                checked,
                shortcut,
                command,
            } => {
                let label = c(label);
                let item = match checked {
                    Some(on) => {
                        let item = gtk_check_menu_item_new_with_label(label.as_ptr());
                        // Before connecting, since this activates the item.
                        gtk_check_menu_item_set_active(item, i32::from(*on));
                        item
                    }
                    None => gtk_menu_item_new_with_label(label.as_ptr()),
                };
                if let Some(shortcut) = shortcut {
                    let (key, modifiers) = accel(*shortcut);
                    gtk_accel_label_set_accel(gtk_bin_get_child(item), key, modifiers);
                }
                gtk_widget_set_sensitive(item, i32::from(*enabled));
                connect(item, command, checked.is_some());
                item
            }
        };
        gtk_menu_shell_append(shell, item);
    }
}

unsafe fn accel(shortcut: Shortcut) -> (u32, u32) {
    let key = match shortcut.key {
        ShortcutKey::Character(c) => gdk_unicode_to_keyval(u32::from(c)),
        ShortcutKey::Function(n) => F1 + u32::from(n) - 1,
    };
    let modifiers = [
        (shortcut.primary, CONTROL),
        (shortcut.shift, SHIFT),
        (shortcut.alt, ALT),
    ]
    .into_iter()
    .filter_map(|(on, flag)| on.then_some(flag))
    .sum();
    (key, modifiers)
}

unsafe extern "C" fn free_entry(data: Ptr) {
    drop(Box::from_raw(data.cast::<Entry>()));
}

fn bar_item(item: Ptr, command: &Command, checkable: bool) {
    unsafe {
        let entry = Box::new(Entry {
            command: command.clone(),
            checkable,
        });
        g_object_set_data_full(
            item,
            COMMAND.as_ptr(),
            Box::into_raw(entry).cast(),
            free_entry,
        );
        let id = WINDOWS.with(Windows::current).0 as Ptr;
        g_signal_connect_data(
            item,
            c"activate".as_ptr(),
            activated as *const c_void,
            id,
            null_mut(),
            0,
        );
    }
}

unsafe extern "C" fn activated(item: Ptr, id: Ptr) {
    let entry = &*g_object_get_data(item, COMMAND.as_ptr()).cast::<Entry>();
    in_window(WindowId(id as usize), || {
        if entry.checkable {
            // GTK toggled the mark. Rebuild from the model at the next render.
            STATE.with_borrow_mut(|state| state.model = None);
        }
        match &entry.command {
            Command::System(role) => system(*role),
            command => queue(command.clone()),
        }
    });
}

/// Deliver after GTK has closed the menu or finished the key press.
unsafe fn queue(command: Command) {
    let work = Box::new((WINDOWS.with(Windows::current), command));
    g_timeout_add(16, deliver, Box::into_raw(work).cast());
}

unsafe extern "C" fn deliver(data: Ptr) -> i32 {
    let work = &*data.cast::<(WindowId, Command)>();
    let busy = in_window(work.0, || {
        let id = match &work.1 {
            Command::App(id) => id,
            Command::Standard(item) => {
                standard(*item);
                return false;
            }
            Command::System(_) => return false,
        };
        HOST.with(|slot| {
            // A modal loop may run while an application callback is active.
            let Ok(mut slot) = slot.try_borrow_mut() else {
                return true;
            };
            if let Some(host) = slot.as_mut() {
                host.commit_fields();
                host.model.menu_command(id);
                host.render();
            }
            false
        })
    });
    if busy == Some(true) {
        return 1;
    }
    drop(Box::from_raw(data.cast::<(WindowId, Command)>()));
    0
}

unsafe fn is_a(widget: Ptr, name: &CStr) -> bool {
    let kind = g_type_from_name(name.as_ptr());
    !widget.is_null() && kind != 0 && g_type_check_instance_is_a(widget, kind) != 0
}

/// The window commands of the root window.
unsafe fn standard(item: StandardItem) {
    let (window, fullscreen) = STATE.with_borrow(|state| (state.window as Ptr, state.fullscreen));
    match item {
        // Sends delete-event, as the title bar's close button does.
        StandardItem::Close => gtk_window_close(window),
        StandardItem::Minimize => gtk_window_iconify(window),
        StandardItem::Zoom if gtk_window_is_maximized(window) != 0 => gtk_window_unmaximize(window),
        StandardItem::Zoom => gtk_window_maximize(window),
        StandardItem::Fullscreen if fullscreen || fullscreen::pending() => {
            events::leave_fullscreen(window)
        }
        StandardItem::Fullscreen => gtk_window_fullscreen(window),
        // macOS only, and left out of the menus here.
        StandardItem::About | StandardItem::Services | StandardItem::BringAllToFront => {}
    }
}

/// Editing commands act on the focused text editor.
unsafe fn system(role: Role) {
    let window = STATE.with_borrow(|state| state.window as Ptr);
    if role == Role::Quit {
        gtk_widget_destroy(window);
        return;
    }
    let focus = gtk_window_get_focus(window);
    let entry = is_a(focus, c"GtkEntry");
    let view = is_a(focus, c"GtkTextView");
    if !entry && !view {
        return;
    }
    let signal = match role {
        Role::Cut => c"cut-clipboard",
        Role::Copy => c"copy-clipboard",
        Role::Paste => c"paste-clipboard",
        Role::SelectAll if entry => return gtk_editable_select_region(focus, 0, -1),
        Role::SelectAll => return g_signal_emit_by_name(focus, c"select-all".as_ptr(), 1_i32),
        Role::Undo | Role::Redo if entry => return editing::undo_entry(focus, role == Role::Redo),
        Role::Undo | Role::Redo if view => return editing::undo_view(focus, role == Role::Redo),
        _ => return,
    };
    g_signal_emit_by_name(focus, signal.as_ptr());
}

/// The key without modifiers in the active layout, or in the first one when
/// the active layout has no Latin key there.
unsafe fn pressed(event: Ptr) -> Option<Shortcut> {
    let (mut hardware, mut modifiers) = (0, 0);
    if gdk_event_get_keycode(event, &mut hardware) == 0
        || gdk_event_get_state(event, &mut modifiers) == 0
        || modifiers & OTHER != 0
    {
        return None;
    }
    let keymap = gdk_keymap_get_for_display(gdk_display_get_default());
    // GdkModifierType keeps the active layout group in bits 13 and 14.
    let group = (modifiers >> 13 & 3) as i32;
    let key = [group, 0].into_iter().find_map(|group| {
        let mut keyval = 0;
        let found = gdk_keymap_translate_keyboard_state(
            keymap,
            u32::from(hardware),
            0,
            group,
            &mut keyval,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if found == 0 {
            return None;
        }
        if (F1..F1 + 24).contains(&keyval) {
            return Some(ShortcutKey::Function((keyval - F1 + 1) as u8));
        }
        char::from_u32(gdk_keyval_to_unicode(keyval))
            .filter(char::is_ascii_graphic)
            .map(ShortcutKey::Character)
    })?;
    Some(Shortcut {
        key,
        primary: modifiers & CONTROL != 0,
        shift: modifiers & SHIFT != 0,
        alt: modifiers & ALT != 0,
    })
}

unsafe extern "C" fn key_press(window: Ptr, event: Ptr, id: Ptr) -> i32 {
    let Some(pressed) = pressed(event) else {
        return 0;
    };
    in_window(WindowId(id as usize), || {
        let command = STATE.with_borrow(|state| menu::accelerator(&state.menus, pressed).cloned());
        let Some(command) = command else {
            return 0;
        };
        // An input method finishes its composition first.
        let focus = gtk_window_get_focus(window);
        let composed = if is_a(focus, c"GtkEntry") {
            gtk_entry_im_context_filter_keypress(focus, event) != 0
        } else {
            is_a(focus, c"GtkTextView")
                && gtk_text_view_im_context_filter_keypress(focus, event) != 0
        };
        if !composed {
            queue(command);
        }
        1
    })
    .unwrap_or(0)
}

unsafe extern "C" fn window_state(_: Ptr, event: *const [usize; 4], _: Ptr) -> i32 {
    #[repr(C)]
    struct Change {
        kind: i32,
        window: Ptr,
        send_event: i8,
        changed: u32,
        state: u32,
    }
    // GDK_WINDOW_STATE_FULLSCREEN
    let fullscreen = (*event.cast::<Change>()).state & (1 << 4) != 0;
    let bar = STATE.with_borrow_mut(|state| {
        state.fullscreen = fullscreen;
        state.bar as Ptr
    });
    if !bar.is_null() {
        gtk_widget_set_visible(bar, i32::from(!fullscreen));
    }
    0
}

struct Choices {
    main_loop: Ptr,
    selected: RefCell<Option<String>>,
    done: Cell<bool>,
}

unsafe extern "C" fn chosen(item: Ptr, data: Ptr) {
    let choices = &*data.cast::<Choices>();
    let entry = &*g_object_get_data(item, COMMAND.as_ptr()).cast::<Entry>();
    if let Command::App(id) = &entry.command {
        *choices.selected.borrow_mut() = Some(id.clone());
    }
    choices.done.set(true);
    g_main_loop_quit(choices.main_loop);
}

unsafe extern "C" fn dismissed(_: Ptr, data: Ptr) {
    let choices = &*data.cast::<Choices>();
    choices.done.set(true);
    g_main_loop_quit(choices.main_loop);
}

pub(crate) fn context_menu(nodes: &[Node], at: Option<[i32; 2]>) -> Option<String> {
    if POPUP_OPEN.replace(true) {
        return None;
    }
    let chosen = unsafe { track(nodes, at) };
    POPUP_OPEN.set(false);
    chosen
}

unsafe fn track(nodes: &[Node], at: Option<[i32; 2]>) -> Option<String> {
    let trigger = pointer::trigger_event();
    let anchor = at.and_then(|[x, y]| {
        let window = WINDOWS.with(|windows| {
            windows.root()?;
            windows.native(windows.current())
        })? as Ptr;
        let (left, top) = chrome::content_offset(window);
        Some((gtk_widget_get_window(window), [left + x, top + y, 1, 1]))
    });
    // Without coordinates a pointer menu needs the event that opened it.
    if anchor.is_none() && (at.is_some() || trigger.is_null()) {
        if !trigger.is_null() {
            gdk_event_free(trigger);
        }
        return None;
    }
    let menu = g_object_ref_sink(gtk_menu_new());
    let choices = Choices {
        main_loop: g_main_loop_new(null_mut(), 0),
        selected: RefCell::new(None),
        done: Cell::new(false),
    };
    let data = std::ptr::from_ref(&choices).cast_mut().cast();
    // The signals borrow `choices`, and the menu is destroyed before it.
    fill(menu, nodes, &mut |item, command, checkable| {
        let entry = Box::new(Entry {
            command: command.clone(),
            checkable,
        });
        g_object_set_data_full(
            item,
            COMMAND.as_ptr(),
            Box::into_raw(entry).cast(),
            free_entry,
        );
        g_signal_connect_data(
            item,
            c"activate".as_ptr(),
            chosen as *const c_void,
            data,
            null_mut(),
            0,
        );
    });
    let closed = g_signal_connect_data(
        menu,
        c"deactivate".as_ptr(),
        dismissed as *const c_void,
        data,
        null_mut(),
        0,
    );
    if let Some(window) = WINDOWS.with(|windows| windows.native(windows.current())) {
        chrome_theme::dress_menu(menu, window as Ptr);
    }
    gtk_widget_show_all(menu);
    match &anchor {
        // GDK_GRAVITY_NORTH_WEST for both. GTK flips or slides at the edges.
        Some((window, rect)) => gtk_menu_popup_at_rect(menu, *window, rect, 1, 1, trigger),
        None => gtk_menu_popup_at_pointer(menu, trigger),
    }
    if !trigger.is_null() {
        gdk_event_free(trigger);
    }
    if !choices.done.get() && gtk_widget_get_mapped(menu) != 0 {
        g_main_loop_run(choices.main_loop);
    }
    g_signal_handler_disconnect(menu, closed);
    gtk_menu_popdown(menu);
    gtk_widget_destroy(menu);
    g_object_unref(menu);
    g_main_loop_unref(choices.main_loop);
    choices.selected.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Menu, MenuItem};
    use std::rc::Rc;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_menu_item_activate(item: Ptr);
        fn gtk_editable_get_selection_bounds(editable: Ptr, start: *mut i32, end: *mut i32) -> i32;
        fn gtk_main_iteration_do(blocking: i32) -> i32;
    }

    struct Model {
        shown: Rc<Cell<bool>>,
        hidden: Rc<Cell<bool>>,
        chosen: Rc<RefCell<Vec<String>>>,
    }
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn title(&self) -> &str {
            "Menu"
        }
        fn size(&self) -> (i32, i32) {
            (480, 360)
        }
        fn menu_bar(&self) -> Option<MenuBar> {
            let save = MenuItem::new("save", "저장")
                .checked(false)
                .shortcut(Shortcut::primary('s'));
            self.shown
                .get()
                .then(|| MenuBar::new().menu(Menu::new("파일", vec![save])))
        }
        fn menu_bar_visible(&self) -> bool {
            !self.hidden.get()
        }
        fn menu_command(&mut self, id: &str) {
            self.chosen.borrow_mut().push(id.into());
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            Ui::default()
        }
    }

    /// The first child of a GTK container.
    unsafe fn first(container: Ptr) -> Ptr {
        super::super::scroll::children(container, null_mut())[0]
    }

    unsafe fn default_height(window: Ptr) -> i32 {
        let (mut width, mut height) = (0, 0);
        gtk_window_get_default_size(window, &mut width, &mut height);
        height
    }

    #[test]
    fn an_entry_can_undo_and_redo_without_replaying_replaced_model_values() {
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let window = gtk_window_new(0);
            STATE.with_borrow_mut(|state| state.window = window as usize);
            let entry = gtk_entry_new();
            gtk_container_add(window, entry);
            gtk_window_set_focus(window, entry);
            editing::watch_entry(entry);
            let typed = || {
                CStr::from_ptr(gtk_entry_get_text(entry))
                    .to_string_lossy()
                    .into_owned()
            };
            gtk_entry_set_text(entry, c"가나다".as_ptr());
            gtk_editable_select_region(entry, 1, 3);
            gtk_entry_set_text(entry, c"가123".as_ptr());
            system(Role::Undo);
            assert_eq!(typed(), "가나다");
            let (mut start, mut end) = (0, 0);
            assert_ne!(
                gtk_editable_get_selection_bounds(entry, &mut start, &mut end),
                0
            );
            assert_eq!((start, end), (1, 3));
            system(Role::Redo);
            assert_eq!(typed(), "가123");
            system(Role::Undo);
            editing::set_entry(entry, "새 값");
            system(Role::Redo);
            system(Role::Undo);
            assert_eq!(typed(), "새 값");
            gtk_entry_set_text(entry, c"1".as_ptr());
            g_signal_emit_by_name(entry, c"preedit-changed".as_ptr(), c"ㅎ".as_ptr());
            system(Role::Undo);
            assert_eq!(typed(), "1");
            g_signal_emit_by_name(entry, c"preedit-changed".as_ptr(), c"".as_ptr());
            system(Role::Undo);
            assert_eq!(typed(), "새 값");
            gtk_entry_set_text(entry, c"123".as_ptr());
            system(Role::Redo);
            assert_eq!(typed(), "123");
            gtk_widget_destroy(window);
        });
    }

    #[test]
    fn a_menu_bar_takes_its_own_height_and_delivers_commands() {
        super::super::gtk_test(|| {
            unsafe {
                assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
                let shown = Rc::new(Cell::new(true));
                let chosen = Rc::new(RefCell::new(Vec::new()));
                let hidden = Rc::new(Cell::new(false));
                let model = Model {
                    hidden: hidden.clone(),
                    shown: shown.clone(),
                    chosen: chosen.clone(),
                };
                // Never shown.
                let window = super::super::insert_window(Box::new(model), false);
                let bar_height = height(window);
                assert!(bar_height > 0);
                assert_eq!(default_height(window), 360 + bar_height);
                let bar = STATE.with_borrow(|state| state.bar as Ptr);
                let item = first(gtk_menu_item_get_submenu(first(bar)));
                gtk_menu_item_activate(item);
                for _ in 0..200 {
                    if !chosen.borrow().is_empty() {
                        break;
                    }
                    gtk_main_iteration_do(0);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                assert_eq!(*chosen.borrow(), ["save"]);
                let id = WINDOWS.with(Windows::root).expect("root window");
                let render = || {
                    in_window(id, || {
                        HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render())
                    });
                };
                // Hidden, the bar takes no room and its shortcuts stay.
                hidden.set(true);
                render();
                assert_eq!(height(window), 0);
                assert_eq!(default_height(window), 360);
                assert!(STATE.with_borrow(|state| !state.menus.is_empty()));
                hidden.set(false);
                render();
                assert_eq!(height(window), bar_height);
                shown.set(false);
                render();
                assert_eq!(height(window), 0);
                assert_eq!(default_height(window), 360);
            }
        });
    }
}
