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
        let mut class = ClassBuilder::new(c"NaruRadioButton", class!(NSButton)).unwrap();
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

extern "C" fn linked_radios(sender: Id, _: Sel) -> Id {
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
}

extern "C" fn radio_role(_: Id, _: Sel) -> Id {
    unsafe { msg_send![class!(NSString),stringWithUTF8String:c"AXRadioButton".as_ptr()] }
}
