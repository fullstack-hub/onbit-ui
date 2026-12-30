use super::*;
use objc2_foundation::NSRange;

pub(super) unsafe fn editor(view: Id) -> Id {
    msg_send![view, documentView]
}

pub(super) unsafe fn text(view: Id) -> String {
    let value: *const NSString = msg_send![editor(view), string];
    (*value).to_string()
}

pub(super) unsafe fn set_text(view: Id, value: &str) {
    let _: () = msg_send![editor(view),setString:&*ns(value)];
}

static HINT: u8 = 0;

/// AppKit has no public placeholder for a text view. This one draws the hint
/// where the first line will be, as long as there is no text at all.
fn hinted_class() -> &'static AnyClass {
    extern "C" fn draw(view: Id, _: Sel, rect: NSRect) {
        unsafe {
            let base = class!(NSTextView);
            let _: () = msg_send![super(view, base), drawRect: rect];
            let text: *const NSString = msg_send![view, string];
            let hint = pointer::objc_getAssociatedObject(view, &HINT);
            if hint.is_null() || (*text).length() > 0 || msg_send![view, hasMarkedText] {
                return;
            }
            let area: Id = msg_send![view, enclosingScrollView];
            let ink = match looks::hint(area) {
                Some(rgb) => color(rgb),
                None => msg_send![class!(NSColor), placeholderTextColor],
            };
            let face: Id = msg_send![view, font];
            let values = [ink, face];
            let keys = [NSForegroundColorAttributeName, NSFontAttributeName];
            let attributes: Id = msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr(), forKeys: keys.as_ptr(), count: values.len()];
            let origin: NSPoint = msg_send![view, textContainerOrigin];
            let container: Id = msg_send![view, textContainer];
            let inset: f64 = msg_send![container, lineFragmentPadding];
            let bounds: NSRect = msg_send![view, bounds];
            let place = frame(
                origin.x + inset,
                origin.y,
                (bounds.size.width - 2. * (origin.x + inset)).max(1.),
                (bounds.size.height - origin.y).max(1.),
            );
            let _: () = msg_send![hint, drawInRect: place, withAttributes: attributes];
        }
    }
    unsafe fn redraw(view: Id) {
        let _: () = msg_send![view, setNeedsDisplay: true];
    }
    extern "C" fn changed(view: Id, _: Sel) {
        unsafe {
            let _: () = msg_send![super(view, class!(NSTextView)), didChangeText];
            redraw(view);
        }
    }
    extern "C" fn replaced(view: Id, _: Sel, text: Id) {
        unsafe {
            let _: () = msg_send![super(view, class!(NSTextView)), setString: text];
            redraw(view);
        }
    }
    extern "C" fn marked(view: Id, _: Sel, text: Id, selected: NSRange, range: NSRange) {
        unsafe {
            let _: () = msg_send![super(view, class!(NSTextView)), setMarkedText: text, selectedRange: selected, replacementRange: range];
            redraw(view);
        }
    }
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitHintedText", class!(NSTextView)).unwrap();
        class.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
        class.add_method(sel!(didChangeText), changed as extern "C" fn(Id, Sel));
        class.add_method(sel!(setString:), replaced as extern "C" fn(Id, Sel, Id));
        class.add_method(
            sel!(setMarkedText:selectedRange:replacementRange:),
            marked as extern "C" fn(Id, Sel, Id, NSRange, NSRange),
        );
        class.register()
    })
}

/// The hint of a text area that is kept between renders.
pub(super) unsafe fn set_hint(view: Id, hint: &str) {
    let editor = editor(view);
    let before = pointer::objc_getAssociatedObject(editor, &HINT).cast::<NSString>();
    if before.as_ref().is_none_or(|text| text.to_string() != hint) {
        let text = ns(hint);
        let value = Retained::as_ptr(&text).cast_mut().cast::<Obj>();
        // OBJC_ASSOCIATION_COPY_NONATOMIC
        pointer::objc_setAssociatedObject(editor, &HINT, value, 3);
        let _: () = msg_send![editor, setAccessibilityPlaceholderValue: &*text];
        let _: () = msg_send![editor, setNeedsDisplay: true];
    }
}

pub(super) unsafe fn create(ui: &Ui, index: usize, rect: NSRect, value: &str, scale: f64) -> Id {
    let label = &ui.items[index].text;
    let look = ui.looks.contains_key(&index);
    let class = if look {
        looks::area_class()
    } else {
        class!(NSScrollView)
    };
    let scroll = make(class, rect);
    let _: () = msg_send![scroll,setBorderType:2_usize];
    let (width, height) = text_size(rect);
    let class = if ui.placeholders.contains_key(&index) {
        hinted_class()
    } else {
        class!(NSTextView)
    };
    let text = make(class, frame(0., 0., width, height));
    let _: () = msg_send![text,setRichText:false];
    let _: () = msg_send![text,setAllowsUndo:true];
    let _: () = msg_send![text,setVerticallyResizable:true];
    let _: () = msg_send![text,setHorizontallyResizable:false];
    let _: () = msg_send![text,setMaxSize:NSSize::new(width, f64::MAX)];
    let _: () = msg_send![text,setMinSize:NSSize::new(0., height)];
    let _: () = msg_send![text,setAutoresizingMask:2_usize];
    let container: Id = msg_send![text, textContainer];
    let _: () = msg_send![container,setWidthTracksTextView:true];
    let _: () = msg_send![text,setTextContainerInset:NSSize::new(6. * scale, 6. * scale)];
    let _: () = msg_send![text,setFont:font(Style::Body)];
    let _: () = msg_send![text,setAccessibilityLabel:&*ns(label)];
    let _: () = msg_send![scroll,setDocumentView:text];
    // A new view is empty already.
    if !value.is_empty() {
        set_text(scroll, value);
    }
    scroll
}

/// Place a field that was mounted earlier. A field being edited keeps its
/// editor, so the caret, selection and composition stay.
pub(super) unsafe fn move_field(view: Id, to: NSRect) {
    let before: NSRect = msg_send![view, frame];
    if before == to {
        return;
    }
    // The editor sits in a clip view inside the field.
    let editor: Id = msg_send![view, currentEditor];
    let clip: Id = if editor.is_null() {
        null_mut()
    } else {
        msg_send![editor, superview]
    };
    let text: Option<NSRect> = (!clip.is_null()).then(|| msg_send![clip, frame]);
    let _: () = msg_send![view,setFrame:to];
    let grown = to.size.height - before.size.height;
    if let Some(text) = text.filter(|_| grown != 0.) {
        // AppKit stretches the editor. Keep its line centered instead.
        let mut now: NSRect = msg_send![clip, frame];
        now.origin.y = text.origin.y + (grown / 2.).floor();
        now.size.height = text.size.height;
        let _: () = msg_send![clip,setFrame:now];
    }
}

/// Place a text area that was mounted earlier, with its text view.
pub(super) unsafe fn move_area(view: Id, to: NSRect) {
    let before: NSRect = msg_send![view, frame];
    if before == to {
        return;
    }
    let _: () = msg_send![view,setFrame:to];
    if before.size != to.size {
        let text = editor(view);
        let (width, height) = text_size(to);
        let _: () = msg_send![text,setMaxSize:NSSize::new(width, f64::MAX)];
        let _: () = msg_send![text,setMinSize:NSSize::new(0., height)];
        let _: () = msg_send![text,setFrameSize:NSSize::new(width, height)];
        let _: () = msg_send![text, sizeToFit];
    }
}

/// The text view inside the border of a text area.
fn text_size(rect: NSRect) -> (f64, f64) {
    (
        (rect.size.width - 4.0).max(1.0),
        (rect.size.height - 4.0).max(1.0),
    )
}

pub(super) fn radio_class() -> &'static AnyClass {
    static RADIO: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    RADIO.get_or_init(|| radio_subclass(c"OnbitRadioButton", class!(NSButton)))
}

/// A radio button whose whole area takes a look, see `Ui::segments`.
pub(super) fn segment_class() -> &'static AnyClass {
    static SEGMENT: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    SEGMENT.get_or_init(|| radio_subclass(c"OnbitSegmentButton", looks::button_class()))
}

fn radio_subclass(name: &std::ffi::CStr, base: &AnyClass) -> &'static AnyClass {
    let mut class = ClassBuilder::new(name, base).unwrap();
    // SAFETY: both methods have the signatures of the AppKit ones.
    unsafe {
        // NSButton subclasses can otherwise inherit AXUnknown from NSView.
        class.add_method(
            sel!(accessibilityRole),
            radio_role as extern "C" fn(Id, Sel) -> Id,
        );
        class.add_method(
            sel!(accessibilityLinkedUIElements),
            linked_radios as extern "C" fn(Id, Sel) -> Id,
        );
    }
    class.register()
}

/// AppKit keeps one radio button on among those in a view that share an action,
/// so every group gets an action of its own. It reports like `activate:`.
pub(super) unsafe fn radio_action(target: Id, group: &str) -> Sel {
    extern "C" fn chosen(target: Id, _: Sel, sender: Id) {
        let _: () = unsafe { msg_send![target, activate: sender] };
    }
    static GROUPS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let index = {
        let mut groups = GROUPS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        groups.iter().position(|it| it == group).unwrap_or_else(|| {
            groups.push(group.to_owned());
            groups.len() - 1
        })
    };
    let name = std::ffi::CString::new(format!("onbitRadio{index}:")).unwrap();
    let action = Sel::register(&name);
    let class: *const AnyClass = msg_send![target, class];
    let implementation: unsafe extern "C-unwind" fn() =
        std::mem::transmute(chosen as extern "C" fn(Id, Sel, Id));
    // Does nothing when the class already has it.
    objc2::ffi::class_addMethod(class.cast_mut(), action, implementation, c"v@:@".as_ptr());
    action
}

extern "C" fn linked_radios(sender: Id, _: Sel) -> Id {
    let window: Id = unsafe { msg_send![sender, window] };
    in_native(window, || {
        HOST.with(|slot| unsafe {
            let Ok(holder) = slot.try_borrow() else {
                return null_mut();
            };
            let Some(host) = holder.as_ref() else {
                return null_mut();
            };
            let Some(index) = host.views.iter().position(|&view| view == sender) else {
                return null_mut();
            };
            let Kind::Radio { ref group, .. } = host.ui.items[index].kind else {
                return null_mut();
            };
            let list: Id = msg_send![class!(NSMutableArray), array];
            for (item, &view) in host.ui.items.iter().zip(&host.views) {
                if view != sender
                    && matches!(&item.kind, Kind::Radio { group: other, .. } if other == group)
                {
                    let _: () = msg_send![list,addObject:view];
                }
            }
            list
        })
    })
    .unwrap_or(null_mut())
}

extern "C" fn radio_role(_: Id, _: Sel) -> Id {
    unsafe { msg_send![class!(NSString),stringWithUTF8String:c"AXRadioButton".as_ptr()] }
}

pub(super) fn field_class(secret: bool) -> &'static AnyClass {
    use std::sync::OnceLock;
    static FIELD: OnceLock<&AnyClass> = OnceLock::new();
    static SECURE: OnceLock<&AnyClass> = OnceLock::new();
    let (slot, name, base, cell_class) = if secret {
        (
            &SECURE,
            c"OnbitSecureTextField",
            class!(NSSecureTextField),
            secure_cell_class as extern "C" fn(_, _) -> _,
        )
    } else {
        (
            &FIELD,
            c"OnbitTextField",
            class!(NSTextField),
            plain_cell_class as extern "C" fn(_, _) -> _,
        )
    };
    slot.get_or_init(|| unsafe {
        let mut builder = ClassBuilder::new(name, base).unwrap();
        builder.add_class_method(sel!(cellClass), cell_class);
        builder.add_method(
            sel!(accessibilityRole),
            field_role as extern "C" fn(_, _) -> _,
        );
        looks::extend_field(&mut builder);
        builder.register()
    })
}

extern "C" fn field_role(_: Id, _: Sel) -> Id {
    unsafe { msg_send![class!(NSString), stringWithUTF8String:c"AXTextField".as_ptr()] }
}

extern "C" fn plain_cell_class(_: &AnyClass, _: Sel) -> &'static AnyClass {
    static CELL: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CELL.get_or_init(|| centered_cell(c"OnbitTextFieldCell", class!(NSTextFieldCell)))
}

extern "C" fn secure_cell_class(_: &AnyClass, _: Sel) -> &'static AnyClass {
    static CELL: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CELL.get_or_init(|| centered_cell(c"OnbitSecureTextFieldCell", class!(NSSecureTextFieldCell)))
}

fn centered_cell(name: &std::ffi::CStr, base: &AnyClass) -> &'static AnyClass {
    unsafe {
        let mut builder = ClassBuilder::new(name, base).unwrap();
        builder.add_method(
            sel!(drawInteriorWithFrame:inView:),
            draw_centered as extern "C" fn(_, _, _, _),
        );
        builder.add_method(
            sel!(editWithFrame:inView:editor:delegate:event:),
            edit_centered as extern "C" fn(_, _, _, _, _, _, _),
        );
        builder.add_method(
            sel!(selectWithFrame:inView:editor:delegate:start:length:),
            select_centered as extern "C" fn(_, _, _, _, _, _, _, _),
        );
        builder.register()
    }
}

// Plain empty fields with identical hints often share a row template.
// Keep just the last AppKit measurement, never an editor or a field value.
struct HintMetrics {
    bounds: NSRect,
    face: Retained<Obj>,
    appearance: Retained<Obj>,
    hint: Retained<NSString>,
    direction: isize,
    control_size: usize,
    bezel: usize,
    scale: f64,
    height: f64,
}

unsafe fn hint_height(cell: Id, view: Id, bounds: NSRect) -> Option<f64> {
    if !msg_send![view,isMemberOfClass:field_class(false)]
        || !msg_send![view, isBezeled]
        || !msg_send![view, isEnabled]
        || !msg_send![cell, usesSingleLineMode]
    {
        return None;
    }
    let editor: Id = msg_send![view, currentEditor];
    if !editor.is_null() {
        return None;
    }
    let value: Id = msg_send![cell, stringValue];
    let length: usize = msg_send![value, length];
    if length != 0 {
        return None;
    }
    let hint: *mut NSString = msg_send![cell, placeholderString];
    if hint.is_null() {
        return None;
    }
    let len: usize = msg_send![hint, length];
    if len > 128 {
        return None;
    }
    let face: Id = msg_send![cell, font];
    let appearance: Id = msg_send![view, effectiveAppearance];
    let direction: isize = msg_send![view, userInterfaceLayoutDirection];
    let control_size: usize = msg_send![cell, controlSize];
    let bezel: usize = msg_send![view, bezelStyle];
    let window: Id = msg_send![view, window];
    let scale = if window.is_null() {
        0.
    } else {
        msg_send![window, backingScaleFactor]
    };
    thread_local! {static LAST:std::cell::RefCell<Option<HintMetrics>>=const{std::cell::RefCell::new(None)};}
    let hit = LAST.with_borrow(|last| {
        let x = last.as_ref()?;
        (x.bounds == bounds
            && Retained::as_ptr(&x.face) == face
            && Retained::as_ptr(&x.appearance) == appearance
            && x.direction == direction
            && x.control_size == control_size
            && x.bezel == bezel
            && x.scale == scale
            && *x.hint == *hint)
            .then_some(x.height)
    });
    if hit.is_some() {
        return hit;
    }
    let size: NSSize = msg_send![cell,cellSizeForBounds:bounds];
    let metrics = HintMetrics {
        bounds,
        face: Retained::retain(face)?,
        appearance: Retained::retain(appearance)?,
        hint: msg_send![hint, copy],
        direction,
        control_size,
        bezel,
        scale,
        height: size.height,
    };
    LAST.set(Some(metrics));
    Some(size.height)
}

unsafe fn centered_frame(cell: Id, view: Id, mut rect: NSRect, drawing: bool) -> NSRect {
    let [before, after] = looks::padding(view);
    rect.origin.x += before;
    rect.size.width = (rect.size.width - before - after).max(1.);
    // The cell's intrinsic height includes the font and its native border insets.
    let height = drawing
        .then(|| hint_height(cell, view, rect))
        .flatten()
        .unwrap_or_else(|| {
            let size: NSSize = msg_send![cell, cellSizeForBounds:rect];
            size.height
        });
    if height.is_finite() && height > 0. && height < rect.size.height {
        rect.origin.y += ((rect.size.height - height) / 2.).floor();
        rect.size.height = height;
    }
    rect
}

extern "C" fn draw_centered(cell: Id, _: Sel, rect: NSRect, view: Id) {
    unsafe {
        looks::background(view);
        let superclass = looks::appkit_class(cell);
        let _: () = msg_send![super(cell, superclass),
            drawInteriorWithFrame:centered_frame(cell, view, rect,true), inView: view];
    }
}

extern "C" fn edit_centered(
    cell: Id,
    _: Sel,
    rect: NSRect,
    view: Id,
    editor: Id,
    delegate: Id,
    event: Id,
) {
    unsafe {
        let superclass = looks::appkit_class(cell);
        let _: () = msg_send![super(cell, superclass),
            editWithFrame:centered_frame(cell, view, rect,false), inView: view, editor: editor, delegate: delegate, event: event];
    }
}

extern "C" fn select_centered(
    cell: Id,
    _: Sel,
    rect: NSRect,
    view: Id,
    editor: Id,
    delegate: Id,
    start: isize,
    length: isize,
) {
    unsafe {
        let superclass = looks::appkit_class(cell);
        let _: () = msg_send![super(cell, superclass),
            selectWithFrame:centered_frame(cell, view, rect,false), inView: view, editor: editor, delegate: delegate, start: start, length: length];
    }
}

#[test]
fn radio_groups_in_one_view_stay_on_separately() {
    extern "C" fn activate(_: Id, _: Sel, _: Id) {}
    autoreleasepool(|_| unsafe {
        let mut class = ClassBuilder::new(c"OnbitRadioProbe", class!(NSObject)).unwrap();
        class.add_method(sel!(activate:), activate as extern "C" fn(Id, Sel, Id));
        let target: Id = msg_send![class.register(), new];
        let parent = make(class!(NSView), frame(0., 0., 200., 200.));
        let radio = |group: &str, y: f64| {
            let view = make(radio_class(), frame(0., y, 100., 20.));
            let _: () = msg_send![view, setButtonType: 4_usize];
            let _: () = msg_send![view, setTarget: target];
            let _: () = msg_send![view, setAction: radio_action(target, group)];
            let _: () = msg_send![parent, addSubview: view];
            view
        };
        let views = [
            radio("theme", 0.),
            radio("theme", 30.),
            radio("route", 60.),
            radio("route", 90.),
        ];
        let states = || views.map(|view| -> isize { msg_send![view, state] });
        for view in [views[0], views[2]] {
            let _: () = msg_send![view, setState: 1_isize];
        }
        assert_eq!(states(), [1, 0, 1, 0]);
        let _: () = msg_send![views[1], performClick: null_mut::<Obj>()];
        assert_eq!(states(), [0, 1, 1, 0]);
        let _: () = msg_send![target, release];
    });
}

#[test]
fn a_moved_editor_keeps_its_view_and_takes_the_new_frame() {
    use std::{cell::Cell, rc::Rc};
    /// Rows above the editors.
    struct Model(Rc<Cell<i32>>);
    impl Application for Model {
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let rows = self.0.get();
            for row in 0..rows {
                ui.text([0, row * 20, 200, 20], "Row", Style::Body);
            }
            let (y, w) = (rows * 20, 200 + rows * 10);
            let hint = if rows == 0 { "Name" } else { "Full name" };
            ui.field([0, y, w, 30], hint, "name", false);
            ui.field([0, y + 40, w, 30], "Password", "password", true);
            ui.text_area([0, y + 80, w, 60 + rows * 10], "Notes", "notes");
            ui
        }
    }
    let rows = Rc::new(Cell::new(0));
    scroll::tests::with_app(Box::new(Model(rows.clone())), |run| {
        let editors = || {
            let mut views = Vec::new();
            run(&mut |host| views = host.views[host.views.len() - 3..].to_vec());
            views
        };
        run(&mut |host| unsafe { host.render() });
        let before = editors();
        for count in [3, 1, 0] {
            rows.set(count);
            run(&mut |host| unsafe { host.render() });
            assert_eq!(editors(), before);
            let (y, w) = (f64::from(count * 20), f64::from(200 + count * 10));
            let tall = f64::from(60 + count * 10);
            let frames = [
                frame(0., 300. - y - 30., w, 30.),
                frame(0., 300. - y - 70., w, 30.),
                frame(0., 300. - y - 80. - tall, w, tall),
            ];
            for (view, wanted) in before.iter().zip(frames) {
                let now: NSRect = unsafe { msg_send![*view, frame] };
                assert_eq!(now, wanted);
            }
            unsafe {
                let text: NSRect = msg_send![editor(before[2]), frame];
                assert_eq!(text.size.width, w - 4.);
                let hint: *const NSString = msg_send![before[0], placeholderString];
                let wanted = if count == 0 { "Name" } else { "Full name" };
                assert_eq!((*hint).to_string(), wanted);
            }
        }
    });
}

#[test]
fn empty_field_hints_match_native_metrics_and_skip_private_values() {
    scroll::tests::appkit_test!("ONBIT_TEST_EMPTY_HINTS", exercise);
    fn exercise() {
        autoreleasepool(|_| unsafe {
            let field = |secret: bool| {
                let view = make(field_class(secret), frame(0., 0., 184., 36.));
                let _: () = msg_send![view,setBezelStyle:1_usize];
                let _: () = msg_send![view,setFont:font(Style::Body)];
                let cell: Id = msg_send![view, cell];
                let _: () = msg_send![cell,setUsesSingleLineMode:true];
                let _: () = msg_send![view,setPlaceholderString:&*ns("Name")];
                (view, cell)
            };
            let bounds = frame(0., 0., 184., 36.);
            let (secure, cell) = field(true);
            assert!(hint_height(cell, secure, bounds).is_none());
            for _ in 0..2 {
                let (view, cell) = field(false);
                for (hint, width) in [
                    ("Name", 184.),
                    ("Name", 184.),
                    ("이름", 82.),
                    ("Item", 140.),
                ] {
                    let _: () = msg_send![view,setPlaceholderString:&*ns(hint)];
                    let rect = frame(0., 0., width, 36.);
                    let native: NSSize = msg_send![cell,cellSizeForBounds:rect];
                    assert_eq!(hint_height(cell, view, rect), Some(native.height));
                    assert_eq!(
                        centered_frame(cell, view, rect, true),
                        centered_frame(cell, view, rect, false)
                    );
                }
                let _: () = msg_send![view,setStringValue:&*ns("typed")];
                assert!(hint_height(cell, view, bounds).is_none());
                let _: () = msg_send![view,setStringValue:&*ns("")];
                let _: () = msg_send![view,setEnabled:false];
                assert!(hint_height(cell, view, bounds).is_none());
                let _: () = msg_send![view,setEnabled:true];
                let _: () = msg_send![view,setBezeled:false];
                assert!(hint_height(cell, view, bounds).is_none());
            }
        });
    }
}
