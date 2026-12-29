//! Single-line captions use the native text field cell without the field's
//! additional label subview. The cell still shapes and truncates the text.
use super::*;
use pointer::{objc_getAssociatedObject as get, objc_setAssociatedObject as set};

pub(super) fn label(item: &Item, style: Style) -> &'static AnyClass {
    if item.action.is_empty() && style.custom_font().is_none() && !item.text.contains(['\r', '\n'])
    {
        label_class()
    } else {
        decoration(false)
    }
}

// A standalone caption owns its pixels. Grouped captions use the row's
// backing store and inherit its appearance. Both paths use fixed RGB ink.
pub(super) unsafe fn standalone(view: Id) {
    let fixed: Id = msg_send![class!(NSAppearance),appearanceNamed:objc2_foundation::ns_string!("NSAppearanceNameAqua")];
    let _: () = msg_send![view,setAppearance:fixed];
    if msg_send![view,isMemberOfClass:label_class()] {
        let _: () = msg_send![view,setWantsLayer:true];
    }
}

// Set up the native cell and the final frame before allocating a standalone
// backing layer. A new control has no editor or observers to notify yet.
pub(super) unsafe fn create(
    item: &Item,
    style: Style,
    theme: Theme,
    mut frame: NSRect,
    grouped: bool,
) -> Id {
    let lines = fit_label(&mut frame, &item.text, style);
    let view = make(label(item, style), frame);
    let target = prepare(view);
    if item.centered {
        let _: () = msg_send![target,setAlignment:1_isize];
    }
    let _: () = msg_send![target,setStringValue:&*ns(&item.text)];
    let _: () = msg_send![target,setFont:font(style)];
    let _: () = msg_send![target,setTextColor:color(style.rgb())];
    let _: () = msg_send![target,setLineBreakMode:4_isize];
    labels::highlight(view, item, style, theme);
    if lines > 1. {
        let _: () = msg_send![view,setMaximumNumberOfLines:lines as isize];
    } else {
        let cell: Id = msg_send![view, cell];
        let _: () = msg_send![cell,setUsesSingleLineMode:true];
    }
    if !grouped {
        standalone(view);
    }
    view
}

#[cfg(test)]
unsafe fn configure(view: Id, grouped: bool) {
    prepare(view);
    if !grouped {
        standalone(view);
    }
}

unsafe fn prepare(view: Id) -> Id {
    let target = if msg_send![view, isMemberOfClass:label_class()] {
        let _: () = msg_send![view,setAccessibilityElement:true];
        let _: () =
            msg_send![view,setAccessibilityRole:objc2_foundation::ns_string!("AXStaticText")];
        // Since macOS 14, an unclipped control can receive the entire
        // viewport as its dirty rect on every scroll. A static label
        // never draws outside its frame.
        let _: () = msg_send![view,setClipsToBounds:true];
        msg_send![view, cell]
    } else {
        view
    };
    let _: () = msg_send![target,setEditable:false];
    let _: () = msg_send![target,setSelectable:false];
    let _: () = msg_send![target,setBordered:false];
    let _: () = msg_send![target,setDrawsBackground:false];
    target
}

// AppKit rebuilds the paragraph style and attribute dictionary on each
// attributedStringValue read of a plain cell. Reuse them only on a plain
// caption that has already changed, never on a rich or editable control.
// The native cell still owns the current string and accessibility value.
static PLAIN: u8 = 0;

pub(super) unsafe fn changing(view: Id) {
    if !msg_send![view, isMemberOfClass:label_class()] || !get(view, &PLAIN).is_null() {
        return;
    }
    let cell: Id = msg_send![view, cell];
    let alignment: isize = msg_send![cell, alignment];
    let enabled: bool = msg_send![cell, isEnabled];
    if !matches!(alignment, 0 | 4) || !enabled {
        return;
    }
    let title: Id = msg_send![cell, attributedStringValue];
    let len: usize = msg_send![title, length];
    if len == 0 {
        return;
    }
    let mut range = objc2_foundation::NSRange::new(0, 0);
    let attrs: Id = msg_send![title,attributesAtIndex:0usize,effectiveRange:&raw mut range];
    if range.length == len {
        let snapshot: Id = msg_send![attrs, copy];
        set(view, &PLAIN, snapshot, 1);
        let _: () = msg_send![snapshot, release];
    }
}

pub(super) unsafe fn forget(view: Id) {
    if !get(view, &PLAIN).is_null() {
        set(view, &PLAIN, null_mut(), 1);
    }
}

unsafe fn plain_attributes(view: Id, face: Id) -> Option<Id> {
    let attrs = get(view, &PLAIN);
    if attrs.is_null() {
        return None;
    }
    let saved: Id = msg_send![attrs, objectForKey:NSFontAttributeName];
    if saved != face {
        set(view, &PLAIN, null_mut(), 1);
        return None;
    }
    Some(attrs)
}

unsafe fn plain_title(text: Id, attrs: Id) -> Option<Retained<Obj>> {
    let title: Id = msg_send![class!(NSAttributedString), alloc];
    Retained::from_raw(msg_send![title,initWithString:text,attributes:attrs])
}

// A fitting, left-aligned line needs neither text editing nor a second
// layout for truncation. Shape the entire attributed string, including colors.
// Leave complex scripts, other directions and clipping to NSTextFieldCell.
unsafe fn draw_line(view: Id, context: Option<Id>) -> bool {
    let cell: Id = msg_send![view, cell];
    let text: Id = msg_send![cell, stringValue];
    let length: usize = msg_send![text, length];
    let mut units = [0_u16; 128];
    if length == 0 || length > units.len() {
        return false;
    }
    let alignment: isize = msg_send![cell, alignment];
    let direction: isize = msg_send![view, userInterfaceLayoutDirection];
    let enabled: bool = msg_send![cell, isEnabled];
    if !enabled || !matches!(alignment, 0 | 4) || direction != 0 {
        return false;
    }
    let _: () = msg_send![text,getCharacters:units.as_mut_ptr(),range:objc2_foundation::NSRange::new(0,length)];
    if !units[..length]
        .iter()
        .all(|&u| matches!(u, 0x20..=0x7e | 0xac00..=0xd7a3))
    {
        return false;
    }
    let face: Id = msg_send![cell, font];
    if face.is_null() {
        return false;
    }
    // A borderless field reserves two points of padding on each side.
    let mut rect: NSRect = msg_send![view, bounds];
    rect.origin.x += 2.;
    rect.size.width -= 4.;
    #[cfg(feature = "diagnostics")]
    let attributes = list_measure::span("caption_attributes");
    let attrs = plain_attributes(view, face);
    if context.is_some() && attrs.is_none() {
        return false;
    }
    let label =
        attrs.and_then(|attrs| button_title::digits::Label::new(&units[..length], attrs, face));
    let ascent: f64 = msg_send![face, ascender];
    #[cfg(feature = "diagnostics")]
    drop(attributes);
    if label
        .as_ref()
        .is_some_and(|l| l.draw(rect, ascent, context))
    {
        return true;
    }
    let plain = attrs.and_then(|attrs| plain_title(text, attrs));
    let title = plain.as_ref().map_or_else(
        || msg_send![cell, attributedStringValue],
        |s| Retained::as_ptr(s).cast_mut(),
    );
    button_title::draw_label(title, rect, ascent, label, context)
}

// Core Animation already supplies a clipped, flipped drawing context for
// each changed row value. Other cells use the standard NSControl draw path.
pub(super) unsafe fn draw_caption(view: Id, context: Id) -> bool {
    if !button_title::flipped(context) {
        return false;
    }
    #[cfg(feature = "diagnostics")]
    let _draw = list_measure::span("row_label");
    let painted = draw_line(view, Some(context));
    #[cfg(test)]
    if painted {
        PAINTED.set(PAINTED.get() + 1);
        FITTED.set(FITTED.get() + 1);
    }
    painted
}

pub(super) fn label_class() -> &'static AnyClass {
    extern "C" fn cell_class(_: &AnyClass, _: Sel) -> &'static AnyClass {
        class!(NSTextFieldCell)
    }
    extern "C" fn flipped(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::YES
    }
    extern "C" fn no_focus(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::NO
    }
    extern "C" fn value(view: Id, _: Sel) -> Id {
        unsafe { msg_send![view, stringValue] }
    }
    extern "C" fn text_color(view: Id, _: Sel, color: Id) {
        unsafe {
            let cell: Id = msg_send![view, cell];
            forget(view);
            let _: () = msg_send![cell,setTextColor:color];
            let _: () = msg_send![view,setNeedsDisplay:true];
        }
    }
    extern "C" fn draw(view: Id, _: Sel, rect: NSRect) {
        unsafe {
            #[cfg(test)]
            PAINTED.set(PAINTED.get() + 1);
            #[cfg(feature = "diagnostics")]
            let _draw = list_measure::span("row_label");
            if draw_line(view, None) {
                #[cfg(test)]
                FITTED.set(FITTED.get() + 1);
                return;
            }
            let _: () = msg_send![super(view, class!(NSControl)), drawRect:rect];
        }
    }

    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitStaticText", class!(NSControl)).unwrap();
        rows::values::register(&mut cls);
        cls.add_class_method(sel!(cellClass), cell_class as extern "C" fn(_, _) -> _);
        cls.add_method(sel!(isFlipped), flipped as extern "C" fn(Id, Sel) -> _);
        cls.add_method(
            sel!(acceptsFirstResponder),
            no_focus as extern "C" fn(Id, Sel) -> _,
        );
        cls.add_method(
            sel!(accessibilityValue),
            value as extern "C" fn(Id, Sel) -> Id,
        );
        cls.add_method(
            sel!(setTextColor:),
            text_color as extern "C" fn(Id, Sel, Id),
        );
        cls.add_method(
            sel!(hitTest:),
            pass_through as extern "C" fn(Id, Sel, NSPoint) -> Id,
        );
        cls.add_method(
            sel!(updateTrackingAreas),
            passive_tracking as extern "C" fn(Id, Sel),
        );
        cls.add_method(
            sel!(resetCursorRects),
            passive_cursor as extern "C" fn(Id, Sel),
        );
        cls.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
        cls.register()
    })
}

#[cfg(test)]
thread_local! {
    static FITTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(super) static PAINTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn use_a_single_static_cell_only_for_passive_built_in_single_lines() {
    let mut ui = Ui::default();
    ui.text([0, 0, 96, 24], "First", Style::Body);
    ui.centered_text([0, 24, 96, 24], "Caption", Style::Heading);
    ui.text([0, 48, 96, 24], "let a = 2;", Style::Code);
    ui.items[2].syntax = Some(vec![(0..3, Style::Accent)].into());
    ui.text([0, 72, 96, 48], "Two\nlines", Style::Body);
    ui.text([0, 120, 96, 24], "Action", Style::Body);
    ui.items[4].action = "open".into();
    ui.text(
        [0, 144, 96, 24],
        "Custom",
        Style::Body.with_font(onbit_core::Font::new(13.5)),
    );
    for (i, item) in ui.items.iter().enumerate() {
        let Kind::Text(style) = item.kind else {
            unreachable!()
        };
        assert_eq!(
            label(item, style),
            if i < 3 {
                label_class()
            } else {
                decoration(false)
            }
        );
    }
}

#[test]
fn reusing_a_caption_updates_and_clears_inline_ink() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let mut ui = Ui::default();
        let style = Style::Code;
        ui.text([0, 0, 190, 18], "let key = 0;", style);
        let plain = &ui.items[0];
        let mut code = plain.clone();
        code.syntax = Some(vec![(0..3, Style::Accent)].into());
        let view = make(label(plain, style), frame(0., 0., 190., 18.));
        configure(view, false);
        let _: () = msg_send![view,setStringValue:&*ns(&plain.text)];
        let _: () = msg_send![view,setFont:font(style)];
        let _: () = msg_send![view,setTextColor:color(style.rgb())];
        let ink = |index: usize| -> Id {
            let text: Id = msg_send![view, attributedStringValue];
            msg_send![text,attribute:NSForegroundColorAttributeName,atIndex:index,effectiveRange:null_mut::<objc2_foundation::NSRange>()]
        };
        for (before, after, expected) in [(plain, &code, Style::Accent), (&code, plain, style)] {
            labels::update(view, before, after, style, Theme::Light, Theme::Light);
            let keyword: bool = msg_send![ink(0),isEqual:color(expected.rgb())];
            let other: bool = msg_send![ink(4),isEqual:color(style.rgb())];
            assert!(keyword && other, "{expected:?}");
        }
    });
}

#[test]
fn replacing_highlighted_code_matches_a_new_cell_across_utf16_boundaries() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let mut ui = Ui::default();
        let style = Style::Code;
        for text in [
            "let a = 0;",
            "fn 이름() { /* 🧭 */ }",
            "🧭 한글 뒤",
            "x",
            "",
            "let b = 2;",
            "plain",
        ] {
            ui.text([0, 0, 350, 22], text, style);
        }
        ui.items[0].syntax = Some(vec![(0..3, Style::Accent), (8..9, Style::Green)].into());
        ui.items[1].syntax = Some(vec![(0..2, Style::Accent), (3..9, Style::Green)].into());
        ui.items[2].syntax = Some(vec![(5..11, Style::Red)].into());
        ui.items[3].syntax = Some(vec![(0..1, Style::Accent)].into());
        ui.items[4].syntax = Some(vec![].into());
        ui.items[5].syntax = ui.items[0].syntax.clone();
        let bounds = frame(0., 0., 350., 22.);
        let view = create(&ui.items[0], style, Theme::Light, bounds, false);
        let mut previous = (&ui.items[0], Theme::Light);
        for (index, theme) in [
            (1, Theme::Light),
            (2, Theme::Dark),
            (2, Theme::Light),
            (3, Theme::Dark),
            (4, Theme::Light),
            (5, Theme::Light),
            (6, Theme::Light),
            (1, Theme::Light),
            (6, Theme::Light),
        ] {
            let item = &ui.items[index];
            labels::update(view, previous.0, item, style, previous.1, theme);
            let fresh = create(item, style, theme, bounds, false);
            let want: Id = msg_send![fresh, attributedStringValue];
            let actual: Id = msg_send![view, attributedStringValue];
            let equal: bool = msg_send![actual,isEqualToAttributedString:want];
            assert!(equal, "different attributes for {index} in {theme:?}");
            let spoken: *const NSString = msg_send![view, accessibilityValue];
            assert_eq!((*spoken).to_string(), item.text);
            previous = (item, theme);
        }
    });
}

#[test]
fn a_caption_keeps_only_uniform_attributes_and_refreshes_its_ink() {
    autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let v = make(label_class(), frame(0., 0., 320., 21.));
        configure(v, true);
        let mut ui = Ui::default();
        let style = Style::Body;
        ui.text([0, 0, 320, 21], "안내", style);
        let mut old = ui.items[0].clone();
        let _: () = msg_send![v,setStringValue:&*ns(&old.text)];
        let _: () = msg_send![v,setFont:font(style)];
        let _: () = msg_send![v,setTextColor:color(style.rgb())];
        let _: () = msg_send![v,setLineBreakMode:4_isize];
        let cell: Id = msg_send![v, cell];
        let _: () = msg_send![cell,setUsesSingleLineMode:true];
        let compare = |expected: bool| {
            let text: Id = msg_send![cell, stringValue];
            let face: Id = msg_send![cell, font];
            let actual = plain_attributes(v, face).and_then(|attrs| plain_title(text, attrs));
            assert_eq!(actual.is_some(), expected);
            if let Some(title) = actual {
                let native: Id = msg_send![cell, attributedStringValue];
                let equal: bool = msg_send![native,isEqualToAttributedString:&*title];
                assert!(equal);
            }
        };
        compare(false);
        for text in ["File 1", "문서 201", "한글과 English", "32 KB"] {
            let mut next = old.clone();
            next.text = text.into();
            labels::update(v, &old, &next, style, Theme::Light, Theme::Light);
            compare(true);
            old = next;
        }
        let mut rich = old.clone();
        rich.syntax = Some(vec![(0..2, Style::Accent)].into());
        labels::update(v, &old, &rich, style, Theme::Light, Theme::Light);
        compare(false);
        labels::update(v, &rich, &old, style, Theme::Light, Theme::Light);
        changing(v);
        compare(true);
        let _: () = msg_send![v,setTextColor:color(0xff00ca)];
        compare(false);
        changing(v);
        compare(true);
        let _: () = msg_send![v,setFont:font(Style::Heading)];
        compare(false);
    });
}

#[test]
fn a_recycled_label_is_static_text_and_leaves_input_to_its_row() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let bounds = frame(0., 0., 184., 19.);
        let parent = make(class!(NSView), bounds);
        let view = make(label_class(), bounds);
        configure(view, false);
        let _: () = msg_send![parent, addSubview:view];
        let _: () = msg_send![view, setFont:font(Style::Body)];
        for text in ["File 1", "문서 2", "🙂", "File 3"] {
            let _: () = msg_send![view, setStringValue:&*ns(text)];
            let _: () = msg_send![parent, layoutSubtreeIfNeeded];
            let role: *const NSString = msg_send![view, accessibilityRole];
            let value: *const NSString = msg_send![view, accessibilityValue];
            let element: bool = msg_send![view, isAccessibilityElement];
            let hit: Id = msg_send![view,hitTest:NSPoint::new(8.,8.)];
            let focus: bool = msg_send![view, acceptsFirstResponder];
            assert!(element && hit.is_null() && !focus);
            assert!(!role.is_null() && !value.is_null());
            assert_eq!((*role).to_string(), "AXStaticText");
            assert_eq!((*value).to_string(), text);
            let children: Id = msg_send![view, subviews];
            let count: usize = msg_send![children, count];
            assert_eq!(count, 0);
        }
    });
}

#[test]
fn moving_a_static_label_keeps_its_pixels_until_the_text_or_color_changes() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let bounds = frame(0., 0., 184., 19.);
        let parent = make(class!(NSView), frame(0., 0., 400., 300.));
        let view = make(label_class(), bounds);
        let _: () = msg_send![parent,setWantsLayer:true];
        configure(view, false);
        let _: () = msg_send![view,setFont:font(Style::Body)];
        let _: () = msg_send![view,setTextColor:color(0x101010)];
        let _: () = msg_send![view,setStringValue:&*ns("File 1")];
        let _: () = msg_send![parent,addSubview:view];
        let layer: Id = msg_send![view, layer];
        let draw = || {
            let _: () = msg_send![parent, layoutSubtreeIfNeeded];
            let _: () = msg_send![view, displayIfNeeded];
            let _: () = msg_send![layer, displayIfNeeded];
            PAINTED.get()
        };
        let start = PAINTED.get();
        let painted = draw();
        assert!(painted > start);
        for i in 1..=8 {
            let _: () = msg_send![view,setFrameOrigin:NSPoint::new(0.,(i*20).into())];
            assert_eq!(draw(), painted);
        }
        let _: () = msg_send![view,setStringValue:&*ns("File 2")];
        let changed = draw();
        assert!(changed > painted);
        let _: () = msg_send![view,setTextColor:color(0xf0f0f0)];
        assert!(draw() > changed);
    });
}

#[test]
fn label_pixels_match_the_native_field() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let long = "a".repeat(129);
        button_title::digits::USED.set(0);
        for (text, style, w, h, from_emoji) in [
            ("let name = \"가나다\";", Style::Code, 218., 18., false),
            ("Title", Style::Title, 242., 29., true),
            ("가나다", Style::Heading, 218., 21., true),
            ("Preview", Style::OnAvatar, 41., 21., true),
            ("let mut value = 1;", Style::Code, 218., 18., true),
            ("123.456", Style::Mono, 102., 19., true),
            ("중앙", Style::Body, 25., 19., true),
            ("", Style::Body, 118., 19., true),
            ("사진", Style::Body, 110., 19., true),
            ("온빛", Style::Muted, 110., 17., true),
            ("헤더", Style::Mono, 110., 19., true),
            ("Time 12:34", Style::Heading, 144., 21., true),
            ("line 1", Style::Code, 110., 18., true),
            ("e\u{301}", Style::Body, 110., 19., false),
            ("ab👩‍💻cd", Style::Muted, 180., 17., false),
            (long.as_str(), Style::Body, 102., 19., false),
            ("File 123", Style::Body, 190., 19., true),
            ("File 23", Style::Body, 190., 19., true),
            ("File 113", Style::Body, 190., 19., true),
            ("File 1123", Style::Body, 190., 19., true),
            ("File 11123", Style::Body, 190., 19., true),
            ("File 11123", Style::Body, 38., 19., true),
            ("Item 789", Style::Body, 180., 19., true),
            ("Item 77", Style::Body, 180., 19., true),
            ("Item 7789", Style::Body, 180., 19., true),
            ("Item 7789", Style::Body.colored(0x20a7d0), 180., 19., true),
            ("Room 121 A", Style::Muted, 160., 17., true),
            ("Room 12121 A", Style::Muted, 160., 17., true),
            ("File 10420", Style::Body, 620., 19., true),
            ("88 KB", Style::Body, 110., 19., true),
            ("Document 32", Style::Muted, 190., 17., true),
            ("321 KB", Style::Body, 110., 19., true),
            ("Letters AVgj_yK", Style::Body, 210., 19., true),
            ("문서 115", Style::Muted, 180., 17., true),
            ("한글 Text 1", Style::Body, 218., 19., true),
            ("표시 304", Style::Body.colored(0xe1e5e8), 218., 19., true),
            ("🐈 녹색", Style::Body, 218., 19., false),
            ("مرحبا", Style::Body, 218., 19., false),
            ("A", Style::Body, 10., 7., false),
            ("File 456", Style::Body, 28., 19., false),
        ] {
            for centered in [true, false] {
                for scale in [1, 2] {
                    let bounds = frame(0., 0., w, h);
                    let raster = |cls: &'static AnyClass, recycle: bool| {
                        let scroll = make(class!(NSScrollView), bounds);
                        let root = make(class!(NSView), bounds);
                        let _: () = msg_send![scroll,setDrawsBackground:false];
                        let _: () = msg_send![scroll,setDocumentView:root];

                        let v = if cls == label_class() {
                            let mut ui = Ui::default();
                            ui.text([0, 0, w as i32, h as i32], text, style);
                            ui.items[0].centered = centered;
                            create(&ui.items[0], style, Theme::Light, bounds, false)
                        } else {
                            let v = make(cls, bounds);
                            if centered {
                                let _: () = msg_send![v,setAlignment:1_isize];
                            }
                            let _: () = msg_send![v,setWantsLayer:true];
                            configure(v, false);
                            let _: () = msg_send![v,setStringValue:&*ns(text)];
                            let _: () = msg_send![v,setFont:font(style)];
                            let _: () = msg_send![v,setTextColor:color(style.rgb())];
                            let _: () = msg_send![v,setLineBreakMode:4_isize];
                            let cell: Id = msg_send![v, cell];
                            let _: () = msg_send![cell,setUsesSingleLineMode:true];
                            v
                        };
                        let _: () = msg_send![root,addSubview:v];
                        let probe: Id = msg_send![v,bitmapImageRepForCachingDisplayInRect:bounds];
                        let px: isize = msg_send![probe, pixelsWide];
                        let factor = f64::from(scale) * w / px as f64;
                        let rect = frame(0., 0., w * factor, h * factor);
                        let bitmap: Id = msg_send![v,bitmapImageRepForCachingDisplayInRect:rect];
                        let _: () = msg_send![bitmap,setSize:bounds.size];
                        let data: *mut u8 = msg_send![bitmap, bitmapData];
                        let stride: usize = msg_send![bitmap, bytesPerRow];
                        let high: usize = msg_send![bitmap, pixelsHigh];
                        data.write_bytes(0, stride * high);
                        // Inspect the layer tree. cacheDisplayInRect: also calls the
                        // standard field's drawRect: on top of its live label subview.
                        let ctx: Id = msg_send![class!(NSGraphicsContext),graphicsContextWithBitmapImageRep:bitmap];
                        let cg: Id = msg_send![ctx, CGContext];
                        let _: () = msg_send![scroll,setWantsLayer:true];
                        if recycle {
                            let previous = if from_emoji { "🐈" } else { "Hi" };
                            let _: () = msg_send![v,setStringValue:&*ns(previous)];
                            let _: () = msg_send![scroll, layoutSubtreeIfNeeded];
                            let _: () = msg_send![v, setNeedsDisplay:true];
                            let _: () = msg_send![v, displayIfNeeded];
                            changing(v);
                            let _: () = msg_send![v,setStringValue:&*ns(text)];
                        }
                        if text.starts_with("let name") {
                            let mut ui = Ui::default();
                            ui.text([0, 0, w as i32, h as i32], text, style);
                            let item = &mut ui.items[0];
                            item.syntax = Some(
                                vec![(0..3, Style::Accent), (11..text.len() - 1, Style::Green)]
                                    .into(),
                            );
                            labels::highlight(v, item, style, Theme::Light);
                        }
                        let _: () = msg_send![scroll, layoutSubtreeIfNeeded];
                        let _: () = msg_send![v, setNeedsDisplay:true];
                        let _: () = msg_send![v, displayIfNeeded];
                        let layer: Id = msg_send![v, layer];
                        let _: () = msg_send![layer,setContentsScale:f64::from(scale)];
                        let _: () = msg_send![layer, setNeedsDisplay];
                        let _: () = msg_send![layer, displayIfNeeded];
                        let subviews: Id = msg_send![v, subviews];
                        let n: usize = msg_send![subviews, count];
                        for i in 0..n {
                            let child: Id = msg_send![subviews,objectAtIndex:i];
                            let child_layer: Id = msg_send![child, layer];
                            if !child_layer.is_null() {
                                let _: () =
                                    msg_send![child_layer,setContentsScale:f64::from(scale)];
                                let _: () = msg_send![child_layer, setNeedsDisplay];
                                let _: () = msg_send![child_layer, displayIfNeeded];
                            }
                        }
                        let _: () = msg_send![layer,renderInContext:cg];
                        std::slice::from_raw_parts(data, stride * high).to_vec()
                    };
                    let native = raster(decoration(false), false);
                    FITTED.set(0);
                    let single = raster(label_class(), false);
                    if centered
                        || matches!(
                            text,
                            "File 456" | "🐈 녹색" | "مرحبا" | "e\u{301}" | "ab👩‍💻cd" | ""
                        )
                        || text == long
                    {
                        assert_eq!(FITTED.get(), 0, "expected native draw for {text}");
                    } else if matches!(
                        text,
                        "사진"
                            | "온빛"
                            | "헤더"
                            | "File 123"
                            | "문서 115"
                            | "Title"
                            | "가나다"
                            | "line 1"
                            | "Time 12:34"
                    ) {
                        assert!(FITTED.get() > 0, "expected direct draw for {text}");
                    }
                    assert!(text.is_empty() || native.iter().any(|&x| x != 0));
                    assert!(native == single, "{text} at {scale}x, centered={centered}");
                    assert!(
                        native == raster(label_class(), true),
                        "recycled {text} at {scale}x, centered={centered}"
                    );
                }
            }
        }
        assert!(button_title::digits::USED.get() > 0);
    });
}

#[test]
fn row_caption_never_allocates_a_private_layer_before_attachment() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let v = make(label_class(), frame(0., 0., 120., 22.));
        configure(v, true);
        let requested: bool = msg_send![v, wantsLayer];
        let layer: Id = msg_send![v, layer];
        assert!(layer.is_null());
        assert!(!requested);
    });
}

#[test]
fn the_initial_label_frame_and_accessible_value_match_the_model() {
    autoreleasepool(|_| unsafe {
        for (text, style, centered) in [
            ("메모", Style::Body, false),
            ("Hello 👩‍💻", Style::Heading, true),
            ("A\n한글", Style::Muted, false),
            ("", Style::Code, true),
        ] {
            let mut ui = Ui::default();
            ui.text([8, 4, 164, 56], text, style);
            ui.items[0].centered = centered;
            let bounds = frame(8., 4., 164., 56.);
            for grouped in [false, true] {
                let view = create(&ui.items[0], style, Theme::Dark, bounds, grouped);
                let actual: NSRect = msg_send![view, frame];
                let mut expected = bounds;
                fit_label(&mut expected, text, style);
                assert_eq!(actual, expected);
                let title: Retained<NSString> = msg_send![view, stringValue];
                assert_eq!(title.to_string(), text);
                let alignment: isize = msg_send![view, alignment];
                assert_eq!(alignment == 1, centered);
                if !text.contains('\n') {
                    let value: Retained<NSString> = msg_send![view, accessibilityValue];
                    assert_eq!(value.to_string(), text);
                    let owned: bool = msg_send![view, wantsLayer];
                    assert_eq!(owned, !grouped);
                }
            }
        }
    })
}
