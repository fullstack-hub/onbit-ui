use super::*;
use onbit_core::data::{Tree, TreeNode};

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
        let mut class = ClassBuilder::new(c"OnbitTreeDataSource", class!(NSObject)).unwrap();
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
    let column: Id = msg_send![column_alloc,initWithIdentifier:&*ns("onbit.tree")];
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
    // AppKit reads the roots when the data source is installed. Reloading
    // after attaching the outline discards the cells it just created.
    let _: () = msg_send![outline,setDataSource:source];
    let _: () = msg_send![source, release];
    let _: () = msg_send![outline,setDelegate:delegate];
    let _: () = msg_send![scroll,setDocumentView:outline];
    if !model.expanded.is_empty() {
        expansion(outline, model);
    }
    let _: () = msg_send![outline, sizeLastColumnToFit];
    scroll
}

pub(super) unsafe fn update(scroll: Id, rect: Option<NSRect>, before: &Tree, model: &Tree) {
    let outline: Id = msg_send![scroll, documentView];
    if let Some(rect) = rect {
        let _: () = msg_send![scroll, setFrame:rect];
    }
    // A size change must preserve expansion chosen by the user in AppKit.
    if before.expanded != model.expanded {
        expansion(outline, model);
    }
    let _: () = msg_send![outline, sizeLastColumnToFit];
}

unsafe fn expansion(outline: Id, model: &Tree) {
    let mut row = 0_isize;
    loop {
        let total: isize = msg_send![outline, numberOfRows];
        if row >= total {
            break;
        }
        let entry: Id = msg_send![outline,itemAtRow:row];
        let key: *const NSString = msg_send![entry,objectAtIndex:0_usize];
        let open: bool = msg_send![outline, isItemExpanded:entry];
        let wanted = model.expanded.contains(&(*key).to_string());
        if wanted && !open {
            let _: () = msg_send![outline,expandItem:entry];
        } else if open && !wanted {
            let _: () = msg_send![outline,collapseItem:entry];
        }
        row += 1;
    }
}

pub(super) unsafe fn cell(outline: &Obj, item: &Obj) -> Id {
    let name = ns("OnbitTreeCell");
    let mut cell: Id = msg_send![outline,makeViewWithIdentifier:&*name,owner:null_mut::<Obj>()];
    if cell.is_null() {
        let row = frame(0., 0., 240., 26.);
        cell = make(class!(NSTableCellView), row);
        let _: () = msg_send![cell,setIdentifier:&*name];
        let icon = make_icon(class!(NSImageView), frame(2., 4., 18., 18.));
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
    set_symbol(icon, symbol.as_str());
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
        let Some(item) = host
            .ui
            .items
            .iter()
            .zip(&host.views)
            .find_map(|(item, &view)| {
                let Kind::Tree(_) = item.kind else {
                    return None;
                };
                let document: Id = msg_send![view, documentView];
                (document == outline).then_some(item)
            })
        else {
            return;
        };
        let event = item
            .event()
            .with(onbit_core::Input::Tree((*key).to_string(), None));
        let pinned: Id = msg_send![outline, retain];
        let _: Id = msg_send![pinned, autorelease];
        host.commit_fields();
        host.app.dispatch(&event);
        host.render();
    });
}

#[test]
fn initial_tree_expansion_loads_nested_rows_once() {
    thread_local! {
        static BINDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    extern "C" fn row(_: Id, _: Sel, outline: Id, _: Id, item: Id) -> Id {
        BINDS.set(BINDS.get() + 1);
        unsafe { cell(&*outline, &*item) }
    }
    autoreleasepool(|_| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitOutlineTestDelegate", class!(NSObject)).unwrap();
        cls.add_method(
            sel!(outlineView:viewForTableColumn:item:),
            row as extern "C" fn(Id, Sel, Id, Id, Id) -> Id,
        );
        let delegate: Retained<Obj> = msg_send![cls.register(), new];
        let node = |key: &str, children| TreeNode {
            key: key.into(),
            label: key.into(),
            children,
        };
        let model = Tree {
            roots: vec![
                node("root", vec![node("branch", vec![node("leaf", vec![])])]),
                node("closed", vec![node("hidden", vec![])]),
                node("other", vec![]),
            ],
            expanded: ["root".into(), "branch".into()].into(),
        };
        let scroll = create(
            frame(0., 0., 360., 200.),
            "Folders",
            &model,
            Retained::as_ptr(&delegate).cast_mut(),
        );
        let outline: Id = msg_send![scroll, documentView];
        let n: isize = msg_send![outline, numberOfRows];
        assert_eq!(n, 5);
        for (i, key) in ["root", "branch", "leaf", "closed", "other"]
            .into_iter()
            .enumerate()
        {
            let v: Id = msg_send![outline,viewAtColumn:0_isize,row:i as isize,makeIfNecessary:true];
            assert!(!v.is_null());
            let label: Id = msg_send![v, textField];
            let s: *const NSString = msg_send![label, stringValue];
            assert_eq!((*s).to_string(), key);
            let icon: Id = msg_send![v, imageView];
            let image: Id = msg_send![icon, image];
            assert!(!image.is_null());
        }
        assert_eq!(BINDS.get(), 5);
        let _: () = msg_send![outline,setDelegate:null_mut::<Obj>()];
    });
}
