# Native controls and windows

[Home](../README.md) · [Building views](composition.md) · [Complete API notes in Korean](native.ko.md)

## Text and focus

A field normally calls `Application::edit` when the user commits. For a search field, opt into changes on each render.

```rust
ui.column([0, 0, 320, 40]).children(|col| {
    col.field("Find", "find").edit_while_typing().field_events();
});
```

Implement `field_key` and `field_focus_changed` to handle navigation. Return true from `field_key` only when you consume the key. Let the native editor manage composition. Custom surfaces receive preedit and committed text separately through window events.

Return a pending `FocusRequest` once from `take_focus_request`. Keep its ID stable. Use `.read_only(true)` for selectable text and `.enabled(false)` to disable interaction. Supply a visible label even when a control has a tooltip.

## Selection

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Open a closed Select | Up or Down | Alt + Down |
| Move in the list | Up or Down | Up or Down |
| First or last choice | Home or End | Home or End |
| Choose or dismiss | Enter or Escape | Enter or Escape |

On Windows and Linux, Down alone leaves the closed Select unchanged. See the [forms examples](../gallery/src/forms.rs) for grouped options and custom appearances.

## Scrolling and drawing

Use `controls::ScrollArea` to clip a region of fields, buttons and drawing surfaces. Identify each area by key in `scrolled`. Return true if the visible range changes what you render. For variable-height rows, keep a [RowList](../gallery/src/rows.rs) in the model. It creates controls for the visible rows and up to four more on either side.

Use [a native surface](../gallery/src/native.rs) for application drawing. Give it an accessible name. Keep native handles on the window thread. Background work can signal an update through the `RedrawHandle` received in `window_ready`.

## Windows and services

- Set minimum content dimensions with `WindowLimits::new().min_size(720, 480)` in `window_limits`. Layout and pointer coordinates use logical units.
- Return another model from `take_new_window` for an independent window. Use `menu_bar` and route its command IDs to `menu_command`.
- Return a file request from `take_file_dialog_request`. Handle cancellation as `Ok(None)` in `file_dialog_finished`. Only macOS can mix files and folders in one picker.
- Pass an RGBA raster to `services::copy_image`. On Linux, a clipboard manager may be needed for the image to survive app exit.

See the [Application trait](../crates/core/src/lib.rs) for callback signatures and the [component index](../COMPONENTS.md) for builders.
