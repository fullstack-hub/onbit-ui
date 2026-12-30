# Native controls and windows

[Home](../README.md) · [Building views](composition.md) · [Component APIs](../COMPONENTS.md) · [한국어](native.ko.md)

[Input](#text-and-focus) · [Windows](#native-window-events) · [Scrolling](#scrolling-and-drawing) · [Appearance](#control-appearance) · [Row lists](#row-lists) · [Menus](#menus) · [Files](#windows-and-services)

## Application icons

Pass a constant `VectorIcon` to `controls::Symbol` or `Ui::icon` wherever you would draw an `Icon`. You can layer one over a button or a list row. System menu items do not use these overlays.

```rust
const COMPUTER: VectorIcon = VectorIcon {
    view_box: [0.0, 0.0, 24.0, 24.0],
    paths: &[
        VectorPath::stroke(
            "M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            1.9,
            LineCap::Butt,
            LineJoin::Miter,
        ),
        VectorPath::stroke("M8 21h8M12 17v4", 1.9, LineCap::Round, LineJoin::Miter),
    ],
};
ui.icon([0, 0, 24, 24], COMPUTER, Style::Accent);
```

Supply a nonempty `view_box`, path data and fill or stroke settings. Paths support absolute and relative M, L, H, V, C, S, Q, T, A and Z commands. Convert shapes and transforms to paths first. Use the [SVG and PNG API](installation.md#svg-and-png-images) to display a complete file. Onbit centers the icon at the display scale, preserves its aspect ratio and uses one style color per layer. Use `VectorIcon::validate` to find invalid paths, missing dimensions, nonpositive stroke widths or coordinates larger than 1,000,000 in magnitude. An invalid icon keeps its layout slot empty.

## Indeterminate progress

Use `controls::Progress::indeterminate(true)` or `Ui::indeterminate_progress` while the total is unknown. The native indicator respects visibility and reduced motion. A Windows marquee requires the Common Controls 6 manifest.

## Opacity

`ui.opacity(0.4, |ui| ...)` applies opacity to each item in the closure. Nested values multiply. Overlapping items remain separate layers. `Control::opacity` and the button builder’s `.opacity` preserve input and accessibility behavior. On Windows, child windows such as fields, editors, trees, calendars and progress indicators need a Windows 8 or later `supportedOS` manifest entry for opacity. Use the application’s renderer to control transparency on a native surface.

## Text and focus

Keep a stable field ID and return the current value from `Application::value`. By default `Application::edit` receives committed edits. For a search field or live preview, opt in on each render.

```rust
use onbit_ui::{Ui, forms::TextArea};

fn search(ui: &mut Ui) {
    ui.column([0, 0, 320, 240]).children(|col| {
        col.field("Search", "query").edit_while_typing();
        col.field("Code", "code").secret().edit_while_typing();
        TextArea::new("Notes", "notes").size(320, 120).edit_while_typing(true).show(col);
    });
}
```

For an explicitly positioned field, call `ui.edit_while_typing("notes")`. The editor reports committed text and keeps preedit local. Returning the same text preserves the caret, selection and undo history. Replacing it during rendering can reset undo history. macOS calls `edit` during input handling. Windows and Linux deliver it on a subsequent pass through the message loop. Linux can combine several changes.

### Field keys

```rust
use onbit_ui::{Application, FieldKey, FieldKeyPress, Ui};

fn render(ui: &mut Ui) {
    ui.column([0, 0, 320, 40]).children(|col| {
        col.field("Find", "find").edit_while_typing().field_events();
    });
    ui.native_surface([0, 40, 320, 200], "terminal");
    ui.focusable_surface("terminal");
}

// Application implementation
fn field_key(&mut self, field: &str, press: FieldKeyPress) -> bool {
    match (field, press.key) {
        ("find", FieldKey::Escape) => self.close_find(),
        ("find", FieldKey::Enter) => self.find(press.modifiers.shift),
        _ => return false,
    }
    true
}

fn field_focus_changed(&mut self, field: &str, focused: bool) {
    if field == "rename" && !focused {
        self.commit_rename();
    }
}
```

Use `ui.field_events("notes")` or `TextArea::field_events(true)` for multiline input. The Gallery’s Form example has a **Keys and focus** option.

- The input method gets the first chance to handle a key. The model receives the updated text before `field_key` and `field_focus_changed`.
- Escape, Enter, Up and Down include modifier state. Backspace is reported only when the field is empty. Return `true` to consume the key and redraw. Return `false` to keep the editor’s default handling.
- Focus callbacks describe moves within the window. Removing an editor does not generate a blur callback. This lets Escape cancel a rename without committing it.
- Mark an application surface as focusable and enable window events to receive keystrokes and composition there. You can also request it with `FocusRequest::new("terminal")`.

### Raw keyboard input

```rust
use onbit_ui::Ui;

fn render(ui: &mut Ui) {
    ui.native_surface([0, 0, 640, 360], "game");
    ui.focusable_surface("game");
    ui.raw_keyboard();
    ui.field([0, 360, 640, 32], "Chat", "chat", false);
}
```

Request `ui.raw_keyboard()` on each render and enable `observes_window_events` for physical keys. Native text fields still use their own input methods. In a Korean layout, `code` identifies the physical key and `key_value` gives the Latin key value. On Windows, the language keys map to `Lang1` and `Lang2`. On macOS, opt into `takes_keys_before_menus()` to intercept shortcuts before the menu handles them. Return `false` from `window_event` to leave a shortcut to the menu.

## Native window events

Enable `Application::observes_window_events()` to receive `window_event`. Each window gets a redraw handle through `window_ready`. Use logical units measured from the top left for pointer positions and `Resized` dimensions. Multiply by the display scale for physical pixels.

- Use `Ui::window_press` with a button’s action key to route the primary press, movement and release to the window in window coordinates. Keyboard and accessibility actions still activate the button.
- For a custom editor, use `ImePreedit` for temporary text and insert `ImeCommit` once. Clear held keys and pointer state on `Focused(false)`, `CancelInput` and `Closed`.
- To request activation, store the request, call `RedrawHandle::request()` and consume it once in `take_activation_request()`. The desktop decides whether to activate the window. On Linux, forward the launcher's `XDG_ACTIVATION_TOKEN` or X11 `DESKTOP_STARTUP_ID` through `take_activation_token()`.
- On macOS, `defer_quit()` gives the model time to finish work before quitting. Handle registered URL opens with `open_url(&str)`.

### Multiple windows

Return a `Box<dyn Application>` from `take_new_window` for an independent model on the same event loop. Use the target window's redraw handle for requests from other threads. Consume close requests in `take_window_close_request()`.

Use `hide_on_close()` if the application can restore a hidden window. To save changes first, enable window events and `defer_window_close()`. In `window_close_requested()`, decide whether to close, hide or leave the window open. Supply a way to reopen it even on Linux desktops without a tray. The primary model owns the tray and macOS reopen and URL events.

### Application drawing

```rust
fn render(&self) -> Ui {
    let mut ui = Ui::default();
    ui.native_surface([0, 0, 960, 540], "screen");
    ui.button([16, 16, 88, 32], "Close", Action::status("Closed"), Button::Normal);
    ui
}

fn native_surface(&mut self, _name: &str, handle: NativeHandle, event: SurfaceEvent) {
    match event {
        SurfaceEvent::Created => self.renderer.attach(handle),
        SurfaceEvent::Resized { width, height, scale } => self.renderer.resize(width, height, scale),
        SurfaceEvent::Visible(visible) => self.renderer.set_paused(!visible),
        SurfaceEvent::Removed => self.renderer.detach(),
    }
}
```

Keep the surface name unique and stable across renders. A new surface receives `Created`, `Resized` and then `Visible(true)`. Supply its first frame when it becomes visible. Move and resize operations can keep the same handle. The application can present updates without rebuilding the view tree.

Use the surface handle only from `Created` through the end of `Removed`. Keep native widget calls on the window thread. The top-level handle comes from `Application::native_window`. On close, surfaces receive `Removed` before the top-level handle is cleared and the window receives `Closed`. Onbit owns the geometry, parent and visibility. Use the GTK drawing widget’s realize and unrealize events for resources tied to its lifetime. On Windows, parent-painted controls above a surface clip its output. Remove or disable obscured controls that should no longer receive input.

### Accessible surfaces and announcements

```rust
ui.native_surface([0, 0, 800, 480], "grid");
ui.surface_accessibility("grid", SurfaceRole::TextArea, "Terminal", self.current_line());
ui.live_region("sharing", &self.sharing_status, Politeness::Polite);
```

Give interactive surfaces meaningful names. A keyed `Ui::live_region` announces new or changed text at the requested priority. Keep the key stable across updates. On GTK 4.14 and later, Onbit calls `gtk_accessible_announce`. On earlier versions it updates the accessible window description.

### Text, selection and pointer details

Report the caret rectangle in logical coordinates through `ime_cursor_area`. `ime_selection` refers to the next `ImePreedit` string. The input method and compositor determine the final candidate position. `key_value` provides the layout-dependent value immediately before a `Key` event. Use committed text for composed characters and accented letters. `click_count` gives the consecutive click count before a pointer press.

### Wakeups and animation

Call `RedrawHandle::wake()` from any thread and drain all pending work in `Application::woken()`. Requests can be combined. Returning `true` schedules a redraw. A handle becomes inactive once its window closes.

While a visible window requests `wants_animation_frames()`, use `animation_frame(frame)` and compute motion from `frame.elapsed` or `frame.delta`. Return `true` for a new render or `false` after updating only your own surface. Finish the animation and stop requesting frames when `frame.reduced_motion` is set. Hiding or minimizing the window suspends animation ticks.

### Position, visibility and full screen

`window_content_bounds_changed(bounds, visible)` reports the content rectangle as `[x, y, width, height]`. Coordinates are points on macOS and physical pixels on Windows and X11. A visible Wayland window can report `(None, true)` because global positions are unavailable. Hidden or minimized windows report `(None, false)`.

Return `WindowMode::Fullscreen` from `initial_window_mode()` to start on the primary display. For later transitions, queue `WindowMode::Fullscreen` or `WindowMode::Windowed`, request a redraw and return the queued mode once from `take_window_mode_request()`. Wait for `WindowEvent::ModeChanged` and use resize events for layout.

## Scrolling and drawing

```rust
fn render(&self) -> Ui {
    let mut ui = Ui::default();
    let content = [0, self.rows.len() as i32 * 40];
    controls::ScrollArea::new().show(&mut ui, [20, 60, 400, 300], "rows", content, |ui, [x, y, w, _]| {
        // Build the visible rows and a few rows on either side.
        for i in self.first..self.last {
            ui.field([x, y + i as i32 * 40, w, 32], "Name", &format!("row.{i}"), false);
        }
    });
    ui
}

fn scrolled(&mut self, _area: &str, position: ScrollPosition) -> bool {
    let [_, y, _, h] = position.visible();
    let first = (y / 40 - 4).max(0) as usize;
    let last = (((y + h) / 40 + 5) as usize).min(self.rows.len());
    let changed = (self.first, self.last) != (first, last);
    (self.first, self.last) = (first, last);
    // Only returning true requests a render.
    changed
}
```

A `controls::ScrollArea` clips fields, buttons, text and drawing surfaces. Assign a distinct key to each area and keep it across renders to retain scroll position, selection, focus and composition. Avoid nesting scroll areas. Put overlays that must extend beyond the viewport outside its closure. To convert a drop point from window to content coordinates, subtract the viewport origin and add `ScrollPosition::offset`.

Scrolling updates the native view. Return `true` from `Application::scrolled` if a new visible range requires rendering. Use `take_scroll_request` to return a target offset with `ScrollRequest::to`, reveal a rectangle or reveal a keyed item. Hidden controls scroll into view when they gain keyboard focus. Keep a gutter for overlay scrollbars. The builder defaults to 18 logical units.

## Control appearance

Use `Theme::from_seed` or `Theme::with_colors` to set accent colors and `Theme::neutral` to control the tint of window and menu backgrounds. Linux window managers may keep system decorations.

```rust
let quiet = Look::new()
    .fill(Fill::Card)
    .border(Fill::Outline)
    .hovered(Shade::new().fill(Fill::Tint).border(Fill::Blue))
    .focused(Shade::new().border(Fill::Blue))
    .radius(10);

ui.look(quiet, |ui| {
    ui.button([20, 20, 160, 36], "View history", Action::none().id("history"), Button::Normal);
    ui.field([20, 64, 240, 36], "Name", "name", false);
    ui.placeholder("Describe the changes", |ui| ui.text_area([20, 108, 240, 96], "Notes", "notes"));
});
let picker = PickerLook {
    trigger: quiet,
    list: quiet,
    chosen: Look::new().fill(Fill::Selected),
    shadow: Some(Shadow::default()),
    max_height: Some(240),
    ..PickerLook::default()
};
ui.picker_look(picker, |ui| ui.select([20, 212, 240, 36], &self.city, self.open, "city", &cities));
ui.shadow(Shadow::default(), |ui| ui.panel([300, 20, 240, 160], Fill::Card, 14));
```

Set fill, border, ink and focus styles in `Look`. Theme roles are resolved at render time. Explicit RGB values stay fixed. Scope changes with `Ui::look` and `Layout::look`. Use `Ui::picker_look` for Select and ComboBox, `Ui::shadow` on a panel and `Ui::placeholder` for an empty editor. An explicit focused border gives a button a custom focus ring on macOS.

A radio group provides one tab stop and arrow navigation. `Ui::mixed(true, ..)` or `.mixed(true)` shows a partially selected checkbox. Activating it requests `true`. `Ui::selected(true, ..)` exposes a button’s selection to screen readers without changing its appearance.

## Row lists

Keep a `collections::RowList` in the model. It creates controls for the visible range and up to four extra rows on either side. Use `set_rows` with unique keys and heights. For fixed heights, use `set_uniform_rows`. Forward the model callbacks to the list.

```rust
struct Files {
    list: collections::RowList,
    names: Vec<String>,
    redraw: Option<RedrawHandle>,
}

fn render(&self) -> Ui {
    let mut ui = Ui::default();
    self.list.show(&mut ui, [0, 0, 480, 400], |ui, [x, y, w, _], row| {
        let name = &self.names[row.index];
        ui.text([x + 12, y + 6, w - 24, 20], name, Style::Body);
        name.clone()
    });
    ui
}
fn dispatch(&mut self, action: &Action) {
    let response = self.list.dispatch(action);
    // response.event: Selection, Activate, Drag, Drop, DragCancelled
}
fn observes_window_events(&self) -> bool {
    true
}
fn window_event(&mut self, event: WindowEvent) -> bool {
    let response = self.list.window_event(&event);
    if response.handled && let Some(redraw) = &self.redraw {
        redraw.request();
    }
    response.handled
}
fn key_value(&mut self, value: Option<&str>) {
    self.list.key_value(value);
}
fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
    self.list.scrolled(area, position)
}
fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
    self.list.take_scroll_request()
}
fn wants_animation_frames(&self) -> bool {
    self.list.wants_animation_frames()
}
fn animation_frame(&mut self, frame: AnimationFrame) -> bool {
    self.list.animation_frame(frame)
}
```

Stable keys preserve the top row when earlier rows change. Arrow keys, Home, End and Page Up or Down navigate the list. Shift extends a selection. Command on macOS and Control elsewhere support additive selection. Double-click or Return sends `Activate`. Enable `draggable(true)` for a drop indicator and edge scrolling. Use `drag_over` and `drag_leave` for external drags. Put labels and icons before interactive controls in the row. Use `spoken` to customize the accessible name, position, count and selection.

## Window limits, focus and tooltips

### Window limits

```rust
fn observes_window_events(&self) -> bool {
    true
}

fn window_limits(&self) -> WindowLimits {
    WindowLimits::new()
        .min_size(720, 480)
        .resizable(!self.signing_in)
}

fn window_aspect(&self) -> Option<WindowAspect> {
    let (w, h) = self.video_size?;
    Some(WindowAspect::new(w, h).excluding(self.panel_width, 40))
}
```

Enable window events for content size limits. Use logical units. `resizable(false)` disables user resizing and maximization. `window_aspect()` constrains manual resizing. Pass the combined side-panel width and toolbar height to `excluding`. The minimum size takes precedence. The window manager may ignore aspect hints, so allow for unused space in your layout. Limits apply on restore for a maximized or full-screen window.

### Requesting focus

```rust
// Queue the request in dispatch.
self.focus = Some(FocusRequest::new("license.0").select_all());

fn take_focus_request(&mut self) -> Option<FocusRequest> {
    self.focus.take()
}
```

Use a button action ID, field key or focusable surface name. Return each request once. After rendering, Onbit drains the requests and applies the last one. Missing or ineligible targets are skipped. The caret goes to the end of a field unless you call `select_all()`.

After dismissing a menu or pressing application-drawn content, return `Some(FocusRequest::window())` to return focus to the window on macOS, Windows and Linux. Pending composition is committed first. The request leaves a background window inactive. Nonfocusable popups ignore focus requests.

### Tooltips

```rust
ui.tooltip("Add file", |ui| {
    ui.button([16, 16, 32, 32], "+", Action::status("add").id("add"), Button::Plain);
});
col.button("Save").tooltip("Write the changes to disk");
```

`Ui::tooltip` applies to items added by the closure. Set a single tooltip with `Control::tooltip` or `ButtonBuilder::tooltip`. Inner values take precedence. Empty strings are ignored. Tooltips on overlaid text or icons belong to the enclosing control. A tooltip that differs from the accessible name can provide help text. On macOS, an icon-only button can show its accessible name automatically. Other platforms use explicit tooltips. Onbit requests a 50 ms delay on macOS and Windows. On Linux it opens a GTK 4 popover when the pointer enters the target.

## Disabled controls and descriptions

```rust
fn render(&self) -> Ui {
    let mut ui = Ui::default();
    ui.enabled(self.signed_in, |ui| {
        ui.field([20, 20, 240, 32], "Name", "name", false);
        ui.button([20, 60, 240, 32], "Save", Action::none().id("save"), Button::Primary);
    });
    ui.choice_groups("zone", &[("kr", "Asia"), ("fr", "Europe")]);
    ui.select([20, 100, 240, 32], &self.zone, self.open, "zone",
        &[("kr", "Seoul"), ("jp", "Tokyo"), ("fr", "Paris")]);
    ui.progress_label("Upload", |ui| ui.progress([20, 150, 240, 8], self.done));
    ui.description("Uses mobile data.", |ui| {
        ui.switch([20, 170, 40, 24], "Sync", Action::none().id("sync"), self.sync)
    });
    ui
}
```

Scope disabled controls with `Ui::enabled(false, ..)` or `Layout::enabled`. Use `choice_groups` for headings, `progress_label` for a progress indicator and `Ui::description` for screen-reader guidance. A switch description also appears below its name. Tab and Shift+Tab move focus after committing text composition. A multiline editor can insert a tab instead.

## Read-only editing

```rust
ui.field([20, 20, 240, 32], "Key", "key", false).read_only(true);
ui.read_only(|ui| ui.text_area([20, 60, 240, 120], "History", "log"));
```

Use `.read_only(true)` or a `Ui::read_only` scope for text that should remain selectable and copyable. Use disabled state when interaction should be unavailable.

## Selection

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Open a closed Select | Up or Down | Alt + Down |
| Move in the list | Up or Down | Up or Down |
| First or last choice | Home or End | Home or End |
| Choose or dismiss | Enter or Escape | Enter or Escape |

On Windows and Linux, Down alone leaves the closed Select unchanged. See the [forms examples](../gallery/src/forms.rs) for grouped options and custom appearances.

## Dashed borders

```rust
ui.dashed_border([20, 20, 240, 96], Fill::Outline, 12, 1);
```

Supply the color, corner radius and thickness (1 to 8). The border paints without accepting input. Dashes and spaces are three times the thickness with a minimum length of four. Keep each side at or below 4,096 logical units.

## Custom progress indicators

```rust
ui.progress_accessibility([20, 20, 240, 8], "Upload", Some(0.4));
ui.panel([20, 20, 240, 8], Fill::Line, 4);
ui.panel([20, 20, 96, 8], Fill::Blue, 4);
```

Expose a native accessibility value at the same position as the custom drawing. Use `None` for unknown progress. Declare it before any overlapping controls.

## Minimize and dialog behavior

Store a minimize request, call `RedrawHandle::request()` and consume it through `take_window_minimize_request`. Popups and hidden windows ignore it. macOS full-screen windows cannot minimize. The Linux window manager may disregard the request. Use `dialog_window` to identify a dialog to supporting screen readers. It leaves modality, appearance and Escape handling to your application.

## Popups and title bars

Return a `Popup` from `Application::popup` to create a borderless window. A popup opened through `take_new_window` follows its owner when the owner closes. Place it with `anchor(x, y)` relative to the owner’s top-left content corner. Initial window bounds take precedence. Without an anchor the popup is centered.

- `transparent` lets unpainted regions pass clicks through. `always_on_top` keeps the popup above other windows.
- `focusable(false)` keeps typing in the owner. The popup cannot host text input in this mode.
- `close_on_outside_click` dismisses it when another window is clicked or another app becomes active. Opening a dialog from the popup suspends dismissal.

Choose `TitleBar::new(height)` when creating the window to extend content into the title bar. Mark draggable areas with `Ui::drag_region`. Controls inside them remain interactive. Use `title_bar_insets_changed` to leave space for window buttons and `traffic_lights(x, y)` for their macOS positions. For a native bar blended into the content, use `Application::blended_title_bar`.

## Menus

```rust
fn menu_bar(&self) -> Option<MenuBar> {
    let save = MenuItem::new("save", "Save").shortcut(Shortcut::primary('s'));
    Some(MenuBar::new().menu(Menu::new("File", vec![save])))
}
```

Build a `MenuItem` with `new`, `submenu` or `separator`. Add `.enabled`, `.checked` or `.shortcut`. A primary shortcut uses Command on macOS and Control on Windows and Linux. The root model supplies the menu bar and receives selected command IDs in `menu_command`.

Both `services::context_menu(items, at)` and `controls::PopupMenu::show_items` return the selected ID. Use the content coordinates from `PointerKind::Down(2)` for a context click. Pass `None` to use the current pointer position. Keep native menu items and their shortcuts synchronized when state changes.

## Windows and services

### Pointer cursors

Set a region with `Ui::cursor(rect, Cursor)` or attach `.cursor(...)` to a layout item or native surface. Later controls, panels and surfaces cover it. Text, icons and images leave the cursor region in effect. Windows maps `Grab` to the link hand and `Grabbing` to the move cursor. Linux follows the desktop cursor theme.

### File drops

Return `true` from `accepts_file_drops` and handle `Enter`, `Move`, `Leave` and `Drop` in `file_drag`. Return `true` over acceptable locations. The callback receives local paths and logical coordinates. Text editors can handle their own drops first.

### File dialogs

Return a file request from `take_file_dialog_request`. Handle cancellation as `Ok(None)` in `file_dialog_finished`. Use `FileDialog::folders()` for directories. Only macOS can mix files and folders in one picker. On Windows and Linux, `files_and_folders()` falls back to selecting multiple files. Offer a separate folder picker. The desktop portal can control the starting folder on Linux.

### Clipboard images

Use `services::copy_image` and `services::paste_image` with a straight-alpha RGBA `media::Raster`. macOS writes PNG and reads PNG or TIFF. Windows writes `CF_DIBV5`. On Linux a clipboard manager may be needed for the image to survive app exit. Access the clipboard while the window has focus on Wayland.

## Fonts and gradients

### Font selection

```rust
let names = fonts::load("assets/MyFont.ttf")?;
let style = Style::Custom(Font::new(15.).family(&names[0]));
ui.text(rect, fonts::wrap(body, style, rect[2]), style);
```

`fonts::load` registers TTF, OTF or TTC files for this process. Load each file before use and keep it available for the application's lifetime. Use `fonts::measure(text, style)` for the logical size and `fonts::wrap` to fit a width. `Style::Muted.with_font(font)` follows the current theme. `Font::color` fixes the color. Select the system monospace face with `Font::monospace()`.

### Linear gradients

```rust
let shade = Gradient::new(180).stop(0.0, 0x111827).stop_alpha(1.0, 0x111827, 0.0);
ui.panel([0, 0, 320, 96], Fill::Gradient(shade), 12);
```

You can place up to eight color stops with independent positions and alpha. Explicit colors stay the same across theme changes. For a fade, vary the alpha of a single color so interpolation stays consistent across backends. On Windows, panels above a native surface expose the parent background through transparent regions.

See the [Application trait](../crates/core/src/lib.rs) for callback signatures and the [component index](../COMPONENTS.md) for builders.
