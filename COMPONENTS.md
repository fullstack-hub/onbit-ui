# Component options

[Home](README.md) · [Gallery tour](docs/gallery.md) · [Building views](docs/composition.md) · [Native controls](docs/native.md) · [한국어](COMPONENTS.ko.md)

Import `onbit_ui::*`. Each row lists public Rust methods. The two Flow examples use the same layout builder with different directions. Methods can be chained before rendering. See the gallery’s Properties tab for a focused example and Full source for the surrounding layout and callbacks. Tooltips (`Ui::tooltip`, `.tooltip` on flow controls), focus requests (`FocusRequest`) and window size limits (`WindowLimits`) apply to every view. See [Native controls](docs/native.md).

| Gallery | Entry point | Options |
|---|---|---|
| Button | `layout::Layout::button` | `.primary`, `.outline`, `.soft`, `.plain`, `.danger`, `.w`, `.h`, `.opacity`, `.tooltip`, `.enabled`, `.look` |
| Radio Button | `forms::RadioGroup` | `.current`, `.vertical`, `Theme::with_colors`, `Ui::segments` (`SegmentLook`) |
| Checkbox | `controls::Checkbox` | `.checked`, `.mixed`, `.height`, `.width`, `Theme::with_colors`, `Ui::mixed` |
| Switch | `forms::Switch` | `.checked`, `.label_first`, `.description`, `.enabled`, `Theme::with_colors` |
| Text Input | `controls::TextInput` | `.show_label`, `.height`, `.width`, `.show(..).edit_while_typing()`, `.show(..).field_events()`, `.enabled`, `.read_only` (`Ui::read_only`) |
| Text Area | `forms::TextArea` | `.size`, `.placeholder`, `.history`, `.history_labels`, `.edit_while_typing`, `.field_events`, `.enabled`, `Ui::read_only` |
| Select | `forms::Select` | `.initial`, `.clear_label`, `.groups`, `.enabled`, [keyboard shortcuts](docs/native.md#selection) |
| Slider | `forms::Slider` | `.range`, `.show_value`, `.suffix`, `.show_labeled` |
| Icons | `controls::Symbol` | `.size`, `.style`, built-in `Icon` or application `VectorIcon` |
| Accordion | `tokens::Accordion` | `.selected`, `.max_items`, `.inset` |
| Alert | `panels::Alert` | `.action_limit`, `.show_body`, `.show_title`, `.live` (`Ui::live_region`) |
| Animation | `Application` | `woken`, `wants_animation_frames`, `animation_frame` |
| Attachment | `tokens::Attachment` | `.size`, `.action`, `.variant` |
| Avatar | `tokens::Avatar` | `.radius`, `.size`, `.variant` |
| Badge | `tokens::Badge` | `.max`, `.show_zero`, `.variant` |
| Bar Chart | `collections::BarChart` | `.maximum`, `.fill` |
| Breadcrumb | `panels::Breadcrumb` | `.skip`, `.limit`, `.inset` |
| Calendar | `forms::Calendar` | `.selected`, `.reset_date`, `.reset_style`, `.show_month` |
| Canvas | `controls::Stroke` | `.width`, `.color`, `.closed` |
| Carousel | `Carousel` | `.arrows_inside`, `.show_page`, `.show_caption`, `.slide_ms`, `.autoplay_ms` |
| Clipboard | `controls::Clipboard` | `.allow_copy`, `.allow_paste`, `.primary_copy`, `.show_image` |
| Code Block | `controls::CodeBlock` | `.line_numbers`, `.first_line`, `.diff_marks`, `.rust(true)`, `.show_rust_window` |
| Color Picker | `forms::ColorPicker` | `.colors`, `.limit`, `.swatch_height` |
| Column Layout | `forms::Flow` | `.horizontal`, `.padding_x`, `.padding_y`, `.gap` |
| Combo Box | `forms::ComboBox` | `.field`, `.search_match`, `.limit`, `.groups`, `.enabled` |
| Command | `panels::Command` | `.search_icon`, `.selected`, `.inset` |
| Context Menu | `controls::PopupMenu` | `.width`, `.height`, `.variant`, `.at` |
| Control Look | `Look` | `.fill`, `.border`, `.ink`, `.hovered`, `.pressed`, `.focused` (`Shade`), `.radius`, `.padding`, `.hint`, `.accent`, `Ui::look`, `Ui::picker_look` (`PickerLook`), `Ui::shadow` (`Shadow`), `Ui::placeholder`, `Ui::selected` |
| Control States | `layout::Layout::button` | `Ui::enabled`, `.enabled`, `Ui::choice_groups`, `.groups`, `Ui::progress_label`, `.accessibility_label`, `Ui::description`, `.description` |
| Cursor | `controls::CursorArea`, `CursorImage` | `.cursor`, `Ui::image_cursor` |
| Custom Text Input | `Application` | `ime_cursor_area`, `ime_selection`, `key_value`, `click_count`, `Ui::raw_keyboard` |
| Description List | `controls::DescriptionList` | `.label_percent`, `.label_style`, `.dividers` |
| Dialog | `panels::Dialog` | `.trigger_style`, `.message`, `.confirm_label`, `.cancel_label` |
| Disclosure | `tokens::Disclosure` | `.expanded`, `.height`, `.enabled` |
| Drag and Drop | `collections::Dock` | `.enabled`, `.lock`, `.targets` |
| Empty | `tokens::Empty` | `.inset`, `.variant`, `.actions` |
| File Picker | `controls::FilePicker` | `.extensions`, `.width`, `.height`, `.variant`, `.dialog`, `FileDialog::folders`, `FileDialog::files_and_folders`, `Ui::dashed_border` |
| Font | `Font` | `.weight`, `.monospace`, `.family`, `.color` |
| Form | `forms::Form` | `.height`, `.secure`, `.error`, `.field(..).field_events()`, `.field(..).read_only()`, `FieldKey::Backspace` |
| Gradient | `Gradient` | `.stop`, `.stop_alpha` |
| Grid | `collections::Grid` | `.columns`, `.rows`, `.gap` |
| Group | `panels::Group` | `.show_title`, `.show_body` |
| Hover Card | `panels::HoverCard` | `.hover_enabled`, `.trigger_style`, `.show_body` |
| Image | `controls::Image` | `.inset`, `.upscale` |
| Link | `tokens::Link` | `.size`, `.action`, `.variant` |
| Marker | `tokens::Marker` | `.size`, `.action`, `.variant` |
| Menu | `panels::Menu` | `.show_selection`, `.limit`, `.inset` |
| Menu Bar | `MenuBar` | `.menu`, `.app_items`, `.labels`, `MenuItem::standard`, `Application::menu_bar_visible` |
| Bubble | `tokens::Bubble` | `.inset`, `.variant`, `.actions` |
| Native Surface | `controls::NativeSurface` | `.inset`, `.cursor`, `.role`, `.label`, `.value` (`Ui::surface_accessibility`), `.focusable` (`Ui::focusable_surface`) |
| Notification | `panels::Notification` | `.offset_x`, `.show_body` |
| Number Input | `forms::NumberInput` | `.step`, `.width` |
| Pagination | `collections::Pages` | `.per_page`, `.index` |
| Password Input | `controls::PasswordInput` | `.show_label`, `.height`, `.width`, `.show(..).edit_while_typing()`, `.show(..).field_events()`, `.enabled`, `Ui::read_only` |
| Popover | `panels::Popover` | `.offset_x`, `.show_body` |
| Popup Window | `Popup` | `.transparent`, `.always_on_top`, `.focusable`, `.close_on_outside_click`, `.anchor` |
| Progress | `controls::Progress` | `.maximum`, `.height`, `.show_label`, `.indeterminate`, `.accessibility_label`, `Ui::progress_accessibility` |
| Rating | `forms::Rating` | `.maximum`, `.current`, `.style` |
| Row Layout | `forms::Flow` | `.horizontal`, `.padding_x`, `.padding_y`, `.gap` |
| Row List | `collections::RowList` | `.draggable`, `.drop_mode`, `.show` |
| SVG and PNG | `media::Image`, `Ui::image` | `from_svg` (feature `svg`), `from_png` (feature `png`), `ImageFit::Contain`, `ImageFit::Stretch`, accessibility name. [Gallery PNG](gallery/src/sunset.png) |
| Scatter Plot | `collections::ScatterPlot` | `.x_range`, `.y_range`, `.fill` |
| Scroll Area | `controls::ScrollArea` | `.axes`, `.gutter`, `Application::scroll_bar_color` |
| Separator | `controls::Separator` | `.vertical`, `.inset`, `.fill` |
| Setting Row | `forms::SettingRow` | `.divider`, `.label_style`, `.description` |
| Sheet | `panels::Sheet` | `.width`, `.show_body` |
| Shimmer | `tokens::Shimmer` | `.phase`, `.running`, `.color`, `.size` |
| Shortcut | `tokens::Shortcut` | `.size`, `.action`, `.variant` |
| Sidebar | `panels::Sidebar` | `.selected`, `.show_selection`, `.inset` |
| Skeleton | `tokens::Skeleton` | `.phase`, `.running`, `.color`, `.size` |
| Spinner | `tokens::Spinner` | `.phase`, `.running`, `.color`, `.size` |
| Split Pane | `collections::SplitPane` | `.gutter`, `.minimum` |
| Status Bar | `controls::StatusBar` | `.padding`, `.background`, `.show_detail` |
| Stepper | `forms::Stepper` | `.step`, `.range`, `.value` |
| Table | `collections::Table` | `.row_height`, `.sort_icons` |
| Tabs | `panels::Tabs` | `.selected`, `.show_selection`, `.inset` |
| Tag | `tokens::Tag` | `.remove`, `.size`, `.variant` |
| Time Picker | `forms::TimePicker` | `.minutes`, `.width` |
| Title Bar | `TitleBar` | `.traffic_lights`, `BlendedTitleBar`, `Application::blended_title_bar`, `Application::dialog_window`, `Application::take_window_minimize_request` |
| Toolbar | `panels::Toolbar` | `.limit`, `.inset`, `.show_selection` |
| Tooltip | `panels::Tooltip` | `.hover_enabled`, `.trigger_style`, `.show_body` |
| Tree | `collections::TreeView` | `.expanded`, `.sort_by_label` |
| Typography | `controls::Typography` | `.style`, `.centered` |
| Virtual List | `collections::VirtualList` | `.first`, `.visible`, `.row_height` |
