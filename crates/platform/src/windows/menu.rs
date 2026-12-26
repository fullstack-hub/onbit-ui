//! The root window's menu bar (HMENU) and popup menus. Windows draws both,
//! keeps popups on screen and provides keyboard and screen reader access.
//! Popups follow the window's theme where Windows allows it (`menu_theme`).
//! The strip of the bar stays in the system's colors.
use super::*;
use crate::menu::{self, Command, Desktop, Node, Role, Titled};
use onbit_core::{MenuBar, Shortcut, ShortcutKey, StandardItem};
use windows_sys::Win32::UI::{
    Input::Ime::{CPS_COMPLETE, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR},
    Input::KeyboardAndMouse::*,
};

/// Posted after a render that changed the model, so that the bar is replaced
/// while no callback borrows the window.
const CHANGED: u32 = WM_APP + 36;
/// Above the dialog ids that `IsDialogMessageW` sends as commands.
const FIRST_ID: usize = 0x100;

#[derive(Default)]
struct State {
    hwnd: isize,
    model: Option<MenuBar>,
    menus: Vec<Titled>,
    /// The application keeps the shortcuts and hides the bar.
    hidden: bool,
    commands: Vec<Command>,
    /// Zero when the model has no bar or the window cannot show one.
    bar: isize,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    static POPUP_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static OPENED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The theme of the menu loop of a bar or the system menu.
    static LOOP_THEME: RefCell<Option<menu_theme::Scope>> = const { RefCell::new(None) };
}

/// How many popup menus this thread has shown.
pub(super) fn opened() -> u32 {
    OPENED.get()
}

/// A popup menu was shown, and has taken the input of its time.
pub(super) fn tracked() {
    OPENED.set(OPENED.get().wrapping_add(1));
}

fn root() -> bool {
    WINDOWS.with(|windows| windows.root() == Some(windows.current()))
        && crate::frame::popup().is_none()
}

/// The model, whether the application hides the bar, and whether this window
/// has room for one.
fn model() -> Option<(Option<MenuBar>, bool, bool)> {
    HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let app = slot.as_ref()?.app.try_borrow().ok()?;
        Some((
            app.menu_bar(),
            !app.menu_bar_visible(),
            crate::frame::title_bar(&**app).is_none(),
        ))
    })
}

/// Called after a render.
pub(super) unsafe fn sync(hwnd: HWND, app: &dyn Application) {
    let changed =
        |state: &State| state.model != app.menu_bar() || state.hidden == app.menu_bar_visible();
    if root() && STATE.with_borrow(changed) {
        PostMessageW(hwnd, CHANGED, 0, 0);
    }
}

unsafe fn wide_label(label: &str, shortcut: Option<Shortcut>) -> Vec<u16> {
    // Ampersands are literal in caller-provided translations.
    let mut text = label.replace('&', "&&").replace('\t', " ");
    if let Some(shortcut) = shortcut {
        text.push('\t');
        text.push_str(&menu::accelerator_text(shortcut));
    }
    wide(&text)
}

unsafe fn fill(native: HMENU, nodes: &[Node], commands: &mut Vec<Command>) {
    for node in nodes {
        match node {
            Node::Separator => {
                AppendMenuW(native, MF_SEPARATOR, 0, null());
            }
            Node::Submenu {
                label,
                enabled,
                children,
            } => {
                let child = CreatePopupMenu();
                fill(child, children, commands);
                let flags = MF_POPUP | if *enabled { 0 } else { MF_GRAYED };
                let label = wide_label(label, None);
                if AppendMenuW(native, flags, child as usize, label.as_ptr()) == 0 {
                    DestroyMenu(child);
                }
            }
            Node::Item {
                label,
                enabled,
                checked,
                shortcut,
                command,
            } => {
                let mut flags = MF_STRING;
                if !enabled {
                    flags |= MF_GRAYED;
                }
                if *checked == Some(true) {
                    flags |= MF_CHECKED;
                }
                let label = wide_label(label, *shortcut);
                AppendMenuW(native, flags, FIRST_ID + commands.len(), label.as_ptr());
                commands.push(command.clone());
            }
        }
    }
}

/// Keep the content's size when a bar appears, disappears or wraps.
unsafe fn set_keeping_content(hwnd: HWND, bar: HMENU) {
    let resize = IsZoomed(hwnd) == 0 && IsIconic(hwnd) == 0;
    let mut before = RECT::default();
    GetClientRect(hwnd, &mut before);
    SetMenu(hwnd, bar);
    let mut after = RECT::default();
    GetClientRect(hwnd, &mut after);
    let delta = before.bottom - after.bottom;
    let mut outer = RECT::default();
    if resize && delta != 0 && GetWindowRect(hwnd, &mut outer) != 0 {
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            outer.right - outer.left,
            outer.bottom - outer.top + delta,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

/// Build the root window's bar from the current model. The caller must not
/// hold the window's state, since resizing sends messages.
pub(super) unsafe fn apply(hwnd: HWND) {
    if !root() {
        return;
    }
    let Some((model, hidden, room)) = model() else {
        return;
    };
    if STATE.with_borrow(|state| state.model == model && state.hidden == hidden) {
        return;
    }
    let menus = model
        .as_ref()
        .map(|model| menu::bar(model, Desktop::Windows))
        .unwrap_or_default();
    let mut commands = Vec::new();
    let mut bar = null_mut();
    if room && !hidden && !menus.is_empty() {
        bar = CreateMenu();
        for titled in &menus {
            let child = CreatePopupMenu();
            fill(child, &titled.children, &mut commands);
            let title = wide_label(&titled.title, None);
            AppendMenuW(bar, MF_POPUP, child as usize, title.as_ptr());
        }
    }
    let old = STATE.with_borrow_mut(|state| {
        state.hwnd = hwnd as isize;
        state.model = model;
        state.menus = menus;
        state.hidden = hidden;
        state.commands = commands;
        std::mem::replace(&mut state.bar, bar as isize) as HMENU
    });
    if !fullscreen::active() && (!old.is_null() || !bar.is_null()) {
        set_keeping_content(hwnd, bar);
    }
    if !old.is_null() {
        DestroyMenu(old);
    }
}

/// Fullscreen hides the bar. Its shortcuts keep working.
pub(super) unsafe fn show(hwnd: HWND, visible: bool) {
    let bar = STATE.with_borrow(|state| (state.hwnd == hwnd as isize).then_some(state.bar));
    if let Some(bar) = bar.filter(|&bar| bar != 0) {
        SetMenu(hwnd, if visible { bar as HMENU } else { null_mut() });
    }
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    // The first argument is true for a popup menu, which `track` themes.
    if msg == WM_ENTERMENULOOP && wp == 0 {
        LOOP_THEME.set(Some(menu_theme::Scope::new()));
        return None;
    }
    if msg == WM_EXITMENULOOP && wp == 0 {
        LOOP_THEME.set(None);
        return None;
    }
    if let Some(result) = menu_theme::bar_message(hwnd, msg, wp, lp) {
        return Some(result);
    }
    if msg == CHANGED {
        apply(hwnd);
        return Some(0);
    }
    if msg == WM_DESTROY && STATE.with_borrow(|state| state.hwnd == hwnd as isize) {
        let state = STATE.take();
        // Windows destroys only an attached menu with its window.
        if state.bar != 0 && GetMenu(hwnd) as isize != state.bar {
            DestroyMenu(state.bar as HMENU);
        }
        return None;
    }
    if msg != WM_COMMAND || lp != 0 || wp >> 16 != 0 {
        return None;
    }
    let command = STATE.with_borrow(|state| {
        (state.hwnd == hwnd as isize)
            .then(|| state.commands.get(wp.checked_sub(FIRST_ID)?).cloned())?
    })?;
    match command {
        Command::App(id) => deliver(hwnd, &id),
        Command::System(role) => system(hwnd, role),
        Command::Standard(item) => standard(hwnd, item),
    }
    Some(0)
}

unsafe fn deliver(hwnd: HWND, id: &str) {
    let focus = GetFocus();
    if !focus.is_null() && has_composition(focus) {
        let context = ImmGetContext(focus);
        if !context.is_null() {
            ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_COMPLETE, 0);
            ImmReleaseContext(focus, context);
        }
    }
    let event = onbit_core::Action::none();
    HOST.with(|slot| {
        crate::dispatch::with_paintable_host(
            slot,
            |host| host.prepare_event(&event),
            |host| host.app.borrow_mut().menu_command(id),
            |host, trigger| {
                if IsWindow(hwnd) != 0 {
                    host.finish_event(hwnd, trigger);
                }
            },
        );
    });
}

/// The window commands, as the title bar's buttons send them.
unsafe fn standard(hwnd: HWND, item: StandardItem) {
    let command = match item {
        StandardItem::Close => SC_CLOSE,
        StandardItem::Minimize => SC_MINIMIZE,
        StandardItem::Zoom if fullscreen::active() => return,
        StandardItem::Zoom if IsZoomed(hwnd) != 0 => SC_RESTORE,
        StandardItem::Zoom => SC_MAXIMIZE,
        StandardItem::Fullscreen => {
            let mode = if fullscreen::active() {
                WindowMode::Windowed
            } else {
                WindowMode::Fullscreen
            };
            return fullscreen::request(hwnd, mode);
        }
        // macOS only, and left out of the menus here.
        StandardItem::About | StandardItem::Services | StandardItem::BringAllToFront => return,
    };
    PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0);
}

/// Whether `hwnd` is a text editor, and if so whether a rich one.
pub(super) unsafe fn editor(hwnd: HWND) -> Option<bool> {
    let mut class = [0_u16; 32];
    let length = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    let class = String::from_utf16_lossy(&class[..length.max(0) as usize]).to_ascii_lowercase();
    let rich = class.starts_with("richedit");
    (rich || class == "edit").then_some(rich)
}

/// EM_SETSEL over the whole text, shared by the menu and its keyboard shortcut.
unsafe fn select_editor_text(focus: HWND) {
    const EM_SETSEL: u32 = 0x00b1;
    SendMessageW(focus, EM_SETSEL, 0, -1);
}

/// Editing commands act on the focused text editor.
pub(super) unsafe fn system(hwnd: HWND, role: Role) {
    if role == Role::Quit {
        DestroyWindow(hwnd);
        return;
    }
    let focus = GetFocus();
    let Some(rich) = editor(focus) else {
        return;
    };
    let (message, wp, lp) = match role {
        Role::Undo => (WM_UNDO, 0, 0),
        // EM_REDO, which only a rich edit control understands.
        Role::Redo if rich => (WM_USER + 84, 0, 0),
        Role::Redo if typing::can_redo(focus) => (WM_UNDO, 0, 0),
        Role::Cut => (WM_CUT, 0, 0),
        Role::Copy => (WM_COPY, 0, 0),
        Role::Paste => (WM_PASTE, 0, 0),
        Role::SelectAll => return select_editor_text(focus),
        _ => return,
    };
    SendMessageW(focus, message, wp, lp);
}

fn pressed_key(virtual_key: u16) -> Option<ShortcutKey> {
    let character = match virtual_key {
        0x30..=0x39 => char::from(virtual_key as u8),
        0x41..=0x5a => char::from(virtual_key as u8).to_ascii_lowercase(),
        VK_OEM_1 => ';',
        VK_OEM_PLUS => '=',
        VK_OEM_COMMA => ',',
        VK_OEM_MINUS => '-',
        VK_OEM_PERIOD => '.',
        VK_OEM_2 => '/',
        VK_OEM_3 => '`',
        VK_OEM_4 => '[',
        VK_OEM_5 => '\\',
        VK_OEM_6 => ']',
        VK_OEM_7 => '\'',
        VK_F1..=VK_F24 => return Some(ShortcutKey::Function((virtual_key - VK_F1 + 1) as u8)),
        _ => return None,
    };
    Some(ShortcutKey::Character(character))
}

/// Run the command bound to a key press. True when the press was taken.
pub(super) unsafe fn accelerator(hwnd: HWND, msg: &MSG) -> bool {
    if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return false;
    }
    let Some(key) = pressed_key(msg.wParam as u16) else {
        return false;
    };
    let down = |key: u16| GetKeyState(i32::from(key)) < 0;
    let pressed = Shortcut {
        key,
        primary: down(VK_CONTROL),
        shift: down(VK_SHIFT),
        alt: down(VK_MENU),
    };
    // AltGr reports Control and Alt and types a character.
    if down(VK_LWIN) || down(VK_RWIN) || pressed.primary && down(VK_RMENU) {
        return false;
    }
    let command = STATE.with_borrow(|state| {
        (state.hwnd == hwnd as isize).then(|| menu::accelerator(&state.menus, pressed).cloned())?
    });
    match command {
        Some(Command::App(id)) => deliver(hwnd, &id),
        Some(Command::Standard(item)) => standard(hwnd, item),
        _ => return false,
    }
    true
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
    let owner = WINDOWS.with(|windows| {
        windows.root()?;
        windows.native(windows.current())
    });
    let owner = owner.map_or_else(|| GetActiveWindow(), |hwnd| hwnd as HWND);
    if owner.is_null() {
        return None;
    }
    let mut point = POINT::default();
    if let Some([x, y]) = at {
        let scale = HOST
            .with(|slot| Some(slot.try_borrow().ok()?.as_ref()?.scale))
            .unwrap_or_else(|| {
                f64::from(windows_sys::Win32::UI::HiDpi::GetDpiForWindow(owner).max(96)) / 96.
            });
        point.x = (f64::from(x) * scale).round() as i32;
        point.y = (f64::from(y) * scale).round() as i32;
        if windows_sys::Win32::Graphics::Gdi::ClientToScreen(owner, &mut point) == 0 {
            return None;
        }
    } else if GetCursorPos(&mut point) == 0 {
        return None;
    }
    let native = CreatePopupMenu();
    if native.is_null() {
        return None;
    }
    let mut commands = Vec::new();
    fill(native, nodes, &mut commands);
    let theme = menu_theme::Scope::new();
    let selected = TrackPopupMenu(
        native,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        point.x,
        point.y,
        0,
        owner,
        null(),
    );
    drop(theme);
    tracked();
    DestroyMenu(native);
    let index = usize::try_from(selected).ok()?.checked_sub(FIRST_ID)?;
    match commands.into_iter().nth(index)? {
        Command::App(id) => Some(id),
        Command::System(_) | Command::Standard(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Menu, MenuItem};
    use std::{cell::Cell, rc::Rc};

    struct Model {
        shown: Rc<Cell<bool>>,
        chosen: Rc<RefCell<Vec<String>>>,
        titled: bool,
    }
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Menu"
        }
        fn title_bar(&self) -> Option<onbit_core::TitleBar> {
            self.titled.then(|| onbit_core::TitleBar::new(40))
        }
        fn size(&self) -> (i32, i32) {
            (480, 360)
        }
        fn menu_bar(&self) -> Option<MenuBar> {
            let save = MenuItem::new("save", "저장").shortcut(Shortcut::primary('s'));
            self.shown
                .get()
                .then(|| MenuBar::new().menu(Menu::new("파일", vec![save])))
        }
        fn menu_command(&mut self, id: &str) {
            self.chosen.borrow_mut().push(id.into());
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &onbit_core::Action) {}
        fn render(&self) -> Ui {
            Ui::default()
        }
    }

    unsafe fn content(hwnd: HWND) -> (i32, i32) {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect);
        (rect.right, rect.bottom)
    }

    unsafe fn save_shortcut(hwnd: HWND) -> bool {
        let mut keys = [0_u8; 256];
        GetKeyboardState(keys.as_mut_ptr());
        let mut pressed = keys;
        pressed[usize::from(VK_CONTROL)] = 0x80;
        SetKeyboardState(pressed.as_ptr());
        let message = MSG {
            hwnd,
            message: WM_KEYDOWN,
            wParam: usize::from(b'S'),
            ..Default::default()
        };
        let taken = accelerator(hwnd, &message);
        SetKeyboardState(keys.as_ptr());
        taken
    }

    fn run(titled: bool) {
        let shown = Rc::new(Cell::new(true));
        let chosen = Rc::new(RefCell::new(Vec::new()));
        let model = Model {
            shown: shown.clone(),
            chosen: chosen.clone(),
            titled,
        };
        with_window(model, false, |hwnd| unsafe {
            assert_eq!(!GetMenu(hwnd).is_null(), !titled);
            let size = content(hwnd);
            assert!(save_shortcut(hwnd));
            if !titled {
                SendMessageW(hwnd, WM_COMMAND, FIRST_ID, 0);
                assert_eq!(*chosen.borrow(), ["save", "save"]);
            }
            shown.set(false);
            apply(hwnd);
            assert!(GetMenu(hwnd).is_null());
            assert_eq!(content(hwnd), size);
            assert!(!save_shortcut(hwnd));
            shown.set(true);
            apply(hwnd);
            assert_eq!(!GetMenu(hwnd).is_null(), !titled);
            assert_eq!(content(hwnd), size);
        });
    }

    #[test]
    fn a_menu_bar_keeps_the_content_size_and_delivers_commands() {
        run(false);
    }

    #[test]
    fn an_extended_title_bar_keeps_only_the_shortcuts() {
        run(true);
    }
}
