use super::*;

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

pub(super) unsafe fn create(rect: NSRect, label: &str, value: &str, scale: f64) -> Id {
    let scroll = make(class!(NSScrollView), rect);
    let _: () = msg_send![scroll,setHasVerticalScroller:true];
    let _: () = msg_send![scroll,setBorderType:2_usize];
    let width = (rect.size.width - 4.0).max(1.0);
    let height = (rect.size.height - 4.0).max(1.0);
    let text = make(class!(NSTextView), frame(0., 0., width, height));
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
    set_text(scroll, value);
    scroll
}

pub(super) fn radio_class() -> &'static AnyClass {
    static RADIO: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    RADIO.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitRadioButton", class!(NSButton)).unwrap();
        // NSButton subclasses can otherwise inherit AXUnknown from NSView.
        class.add_method(
            sel!(accessibilityRole),
            radio_role as extern "C" fn(Id, Sel) -> Id,
        );
        class.add_method(
            sel!(accessibilityLinkedUIElements),
            linked_radios as extern "C" fn(Id, Sel) -> Id,
        );
        class.register()
    })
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

unsafe fn centered_frame(cell: Id, mut rect: NSRect) -> NSRect {
    // The cell's intrinsic height includes the font and its native border insets.
    let size: NSSize = msg_send![cell, cellSizeForBounds:rect];
    if size.height.is_finite() && size.height > 0. && size.height < rect.size.height {
        rect.origin.y += ((rect.size.height - size.height) / 2.).floor();
        rect.size.height = size.height;
    }
    rect
}

extern "C" fn draw_centered(cell: Id, _: Sel, rect: NSRect, view: Id) {
    unsafe {
        let superclass: &AnyClass = msg_send![cell, superclass];
        let _: () = msg_send![super(cell, superclass),
            drawInteriorWithFrame:centered_frame(cell, rect), inView: view];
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
        let superclass: &AnyClass = msg_send![cell, superclass];
        let _: () = msg_send![super(cell, superclass),
            editWithFrame:centered_frame(cell, rect), inView: view, editor: editor, delegate: delegate, event: event];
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
        let superclass: &AnyClass = msg_send![cell, superclass];
        let _: () = msg_send![super(cell, superclass),
            selectWithFrame:centered_frame(cell, rect), inView: view, editor: editor, delegate: delegate, start: start, length: length];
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
