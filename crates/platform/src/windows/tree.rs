use super::*;
use naru_core::data::{Tree, TreeNode};

unsafe fn append(
    hwnd: HWND,
    model: &Tree,
    parent: HTREEITEM,
    nodes: &[TreeNode<String>],
    index: &mut isize,
) {
    for node in nodes {
        *index += 1;
        let mut text = wide(&node.label);
        let item = TVINSERTSTRUCTW {
            hParent: parent,
            hInsertAfter: TVI_LAST,
            Anonymous: TVINSERTSTRUCTW_0 {
                item: TVITEMW {
                    mask: TVIF_TEXT | TVIF_PARAM,
                    pszText: text.as_mut_ptr(),
                    lParam: *index,
                    ..Default::default()
                },
            },
        };
        let handle = SendMessageW(hwnd, TVM_INSERTITEMW, 0, &raw const item as isize) as HTREEITEM;
        if handle != 0 {
            append(hwnd, model, handle, &node.children, index);
            if model.expanded.contains(&node.key) {
                SendMessageW(hwnd, TVM_EXPAND, TVE_EXPAND as usize, handle);
            }
        }
    }
}

pub(super) unsafe fn set_colors(hwnd: HWND, dark: bool) {
    if dark {
        SendMessageW(hwnd, TVM_SETBKCOLOR, 0, rgb(0x202a38) as isize);
        SendMessageW(hwnd, TVM_SETTEXTCOLOR, 0, rgb(0xf5f8ff) as isize);
    } else {
        SendMessageW(hwnd, TVM_SETBKCOLOR, 0, -1);
        SendMessageW(hwnd, TVM_SETTEXTCOLOR, 0, -1);
    }
    InvalidateRect(hwnd, null(), 0);
}

pub(super) unsafe fn replace(hwnd: HWND, model: &Tree, dark: bool) {
    set_colors(hwnd, dark);
    SendMessageW(hwnd, WM_SETREDRAW, 0, 0);
    SendMessageW(hwnd, TVM_DELETEITEM, 0, TVI_ROOT);
    append(hwnd, model, TVI_ROOT, &model.roots, &mut 0);
    SendMessageW(hwnd, WM_SETREDRAW, 1, 0);
    InvalidateRect(hwnd, null(), 0);
}

pub(super) unsafe fn selection(hwnd: HWND, tree: &Tree) -> Option<String> {
    if tree.selection_event.is_empty() {
        return None;
    }
    let handle = SendMessageW(hwnd, TVM_GETNEXTITEM, TVGN_CARET as usize, 0) as HTREEITEM;
    if handle == 0 {
        return None;
    }
    let mut item = TVITEMW {
        mask: TVIF_PARAM,
        hItem: handle,
        ..Default::default()
    };
    if SendMessageW(hwnd, TVM_GETITEMW, 0, &raw mut item as isize) == 0 || item.lParam <= 0 {
        return None;
    }
    let mut stack = vec![tree.roots.iter()];
    let mut remaining = item.lParam;
    while let Some(nodes) = stack.last_mut() {
        if let Some(node) = nodes.next() {
            remaining -= 1;
            if remaining == 0 {
                return Some(format!("{}{}", tree.selection_event, node.key));
            }
            stack.push(node.children.iter());
        } else {
            stack.pop();
        }
    }
    None
}
