use super::*;
use naru_core::data::{Tree, TreeNode};

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_setAssociatedObject(object: Id, key: *const u8, value: Id, policy: usize);
    fn objc_getAssociatedObject(object: Id, key: *const u8) -> Id;
}
static ROOTS: u8 = 0;

unsafe fn child_list(outline: Id, item: Id) -> Id {
    if item.is_null() {
        objc_getAssociatedObject(outline, &ROOTS)
    } else {
        msg_send![item, objectAtIndex:2_usize]
    }
}

extern "C" fn count(_: Id, _: Sel, outline: Id, item: Id) -> isize {
    let count: usize = unsafe { msg_send![child_list(outline, item), count] };
    count as isize
}
extern "C" fn child(_: Id, _: Sel, outline: Id, index: isize, item: Id) -> Id {
    unsafe { msg_send![child_list(outline, item), objectAtIndex:index as usize] }
}
extern "C" fn expandable(this: Id, cmd: Sel, outline: Id, item: Id) -> objc2::runtime::Bool {
    objc2::runtime::Bool::new(count(this, cmd, outline, item) != 0)
}
extern "C" fn object_value(_: Id, _: Sel, _: Id, _: Id, item: Id) -> Id {
    unsafe { msg_send![item, objectAtIndex:1_usize] }
}

fn data_source() -> &'static AnyClass {
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"NaruTreeDataSource", class!(NSObject)).unwrap();
        class.add_method(
            sel!(outlineView:numberOfChildrenOfItem:),
            count as extern "C" fn(Id, Sel, Id, Id) -> isize,
        );
        class.add_method(
            sel!(outlineView:child:ofItem:),
            child as extern "C" fn(Id, Sel, Id, isize, Id) -> Id,
        );
        class.add_method(
            sel!(outlineView:isItemExpandable:),
            expandable as extern "C" fn(Id, Sel, Id, Id) -> objc2::runtime::Bool,
        );
        class.add_method(
            sel!(outlineView:objectValueForTableColumn:byItem:),
            object_value as extern "C" fn(Id, Sel, Id, Id, Id) -> Id,
        );
        class.register()
    })
}

unsafe fn nodes(items: &[TreeNode<String>]) -> Id {
    let list: Id = msg_send![class!(NSMutableArray), arrayWithCapacity:items.len()];
    for item in items {
        let entry: Id = msg_send![class!(NSMutableArray), arrayWithCapacity:3_usize];
        let _: () = msg_send![entry, addObject:&*ns(&item.key)];
        let _: () = msg_send![entry, addObject:&*ns(&item.label)];
        let _: () = msg_send![entry, addObject:nodes(&item.children)];
        let _: () = msg_send![list, addObject:entry];
    }
    list
}

pub(super) unsafe fn create(rect: NSRect, label: &str, model: &Tree, delegate: Id) -> Id {
    let scroll = make(class!(NSScrollView), rect);
    let _: () = msg_send![scroll,setHasVerticalScroller:true];
    let _: () = msg_send![scroll,setBorderType:2_usize];
    let content: Id = msg_send![scroll, contentView];
    let bounds: NSRect = msg_send![content, bounds];
    let outline = make(class!(NSOutlineView), bounds);
    let _: () = msg_send![outline,setAutoresizingMask:2_usize];
    let _: () = msg_send![outline,setHeaderView:null_mut::<Obj>()];
    let _: () = msg_send![outline,setAllowsMultipleSelection:false];
    let _: () = msg_send![outline,setRowHeight:26.0_f64];
    let _: () = msg_send![outline,setIndentationPerLevel:18.0_f64];
    let _: () = msg_send![outline,setAccessibilityLabel:&*ns(label)];
    let column_alloc: Id = msg_send![class!(NSTableColumn), alloc];
    let column: Id = msg_send![column_alloc,initWithIdentifier:&*ns("naru.tree")];
    let _: () = msg_send![column,setWidth:bounds.size.width];
    let cell: Id = msg_send![column, dataCell];
    let _: () = msg_send![cell,setFont:font(Style::Body)];
    let _: () = msg_send![outline,addTableColumn:column];
    let _: () = msg_send![outline,setOutlineTableColumn:column];
    let _: () = msg_send![column, release];

    let source_alloc: Id = msg_send![data_source(), alloc];
    let source: Id = msg_send![source_alloc, init];
    static SOURCE: u8 = 0;
    objc_setAssociatedObject(outline, &SOURCE, source, 1);
    objc_setAssociatedObject(outline, &ROOTS, nodes(&model.roots), 1);
    let _: () = msg_send![outline,setDataSource:source];
    let _: () = msg_send![source, release];
    let _: () = msg_send![outline,setDelegate:delegate];
    let _: () = msg_send![scroll,setDocumentView:outline];
    let _: () = msg_send![outline, reloadData];
    let mut row = 0_isize;
    loop {
        let total: isize = msg_send![outline, numberOfRows];
        if row >= total {
            break;
        }
        let entry: Id = msg_send![outline,itemAtRow:row];
        let key: *const NSString = msg_send![entry,objectAtIndex:0_usize];
        if model.expanded.contains(&(*key).to_string()) {
            let _: () = msg_send![outline,expandItem:entry];
        }
        row += 1;
    }
    scroll
}

pub(super) unsafe fn cell(outline: &Obj, item: &Obj) -> Id {
    let name = ns("NaruTreeCell");
    let mut cell: Id = msg_send![outline,makeViewWithIdentifier:&*name,owner:null_mut::<Obj>()];
    if cell.is_null() {
        let row = frame(0., 0., 240., 26.);
        cell = make(class!(NSTableCellView), row);
        let _: () = msg_send![cell,setIdentifier:&*name];
        let icon = make(class!(NSImageView), frame(2., 4., 18., 18.));
        let _: () = msg_send![icon,setImageScaling:3_usize];
        let _: () = msg_send![cell,addSubview:icon];
        let _: () = msg_send![cell,setImageView:icon];
        let label = make(class!(NSTextField), frame(28., 4., 206., 18.));
        let _: () = msg_send![label,setAutoresizingMask:2_usize];
        let _: () = msg_send![label,setEditable:false];
        let _: () = msg_send![label,setSelectable:false];
        let _: () = msg_send![label,setBordered:false];
        let _: () = msg_send![label,setDrawsBackground:false];
        let _: () = msg_send![label,setLineBreakMode:4_isize];
        let _: () = msg_send![label,setFont:font(Style::Body)];
        let _: () = msg_send![cell,addSubview:label];
        let _: () = msg_send![cell,setTextField:label];
    }
    let children: Id = msg_send![item,objectAtIndex:2_usize];
    let count: usize = msg_send![children, count];
    let icon: Id = msg_send![cell, imageView];
    let symbol = if count == 0 {
        Icon::Document
    } else {
        Icon::Folder
    };
    let image = platform_symbol(symbol.as_str());
    let _: () = msg_send![icon,setImage:image];
    let label: Id = msg_send![cell, textField];
    let text: Id = msg_send![item,objectAtIndex:1_usize];
    let _: () = msg_send![label,setStringValue:text];
    cell
}

pub(super) unsafe fn selection(notification: &Obj) {
    let outline: Id = msg_send![notification, object];
    let row: isize = msg_send![outline, selectedRow];
    if row < 0 {
        return;
    }
    let entry: Id = msg_send![outline,itemAtRow:row];
    if entry.is_null() {
        return;
    }
    let key: *const NSString = msg_send![entry,objectAtIndex:0_usize];
    HOST.with(|slot| {
        let Ok(mut holder) = slot.try_borrow_mut() else {
            return;
        };
        let Some(host) = holder.as_mut() else {
            return;
        };
        let Some(model) = host
            .ui
            .items
            .iter()
            .zip(&host.views)
            .find_map(|(item, &view)| {
                let Kind::Tree(ref model) = item.kind else {
                    return None;
                };
                let document: Id = msg_send![view, documentView];
                (document == outline).then_some(model)
            })
        else {
            return;
        };
        if model.selection_event.is_empty() {
            return;
        }
        let event = format!("{}{}", model.selection_event, *key);
        let pinned: Id = msg_send![outline, retain];
        let _: Id = msg_send![pinned, autorelease];
        host.commit_fields();
        host.app.dispatch(&event);
        host.render();
    });
}
