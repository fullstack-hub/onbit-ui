//! Paint native child controls against the enclosing Onbit surface.
use super::*;

pub(super) fn custom_control(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Check(_) | Kind::Radio { .. } | Kind::Switch(_) | Kind::Range(_)
    )
}

pub(super) unsafe fn attach(hwnd: HWND) {
    editing::SetWindowSubclass(hwnd, paint_control, 1, 0);
}

pub(super) unsafe fn rounded(dc: HDC, rect: RECT, radius: i32, brush: HBRUSH) {
    let region = CreateRoundRectRgn(
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius * 2,
        radius * 2,
    );
    if !region.is_null() {
        FillRgn(dc, region, brush);
        DeleteObject(region);
    }
}

// Inset the cue so it survives child clipping, including rounded corners.
pub(super) unsafe fn focus_ring(dc: HDC, mut area: RECT, scale: i32, radius: i32, color: u32) {
    let pen = CreatePen(PS_SOLID, scale.max(1), rgb(color));
    if pen.is_null() {
        DrawFocusRect(dc, &area);
        return;
    }
    let old = SelectObject(dc, pen);
    let old_fill = SelectObject(dc, GetStockObject(NULL_BRUSH));
    let inset = scale.max(1);
    InflateRect(&mut area, -inset, -inset);
    RoundRect(
        dc,
        area.left,
        area.top,
        area.right,
        area.bottom,
        2 * (radius - inset).max(1),
        2 * (radius - inset).max(1),
    );
    SelectObject(dc, old_fill);
    SelectObject(dc, old);
    DeleteObject(pen);
}
unsafe extern "system" fn paint_control(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_NCDESTROY => {
            editing::RemoveWindowSubclass(hwnd, paint_control, id);
        }
        WM_ERASEBKGND => return 1,
        // An automatic radio button reports a click when it gets the focus,
        // from the keyboard or an assistive tool. Without its token that is
        // not an action.
        WM_SETFOCUS => {
            let token = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let result = editing::DefSubclassProc(hwnd, message, wp, lp);
            if GetWindowLongPtrW(hwnd, GWLP_USERDATA) == 0 {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, token);
            }
            // The system draws its dotted cue at once, and asks for no paint.
            InvalidateRect(hwnd, null(), 0);
            return result;
        }
        WM_KILLFOCUS => {
            let result = editing::DefSubclassProc(hwnd, message, wp, lp);
            InvalidateRect(hwnd, null(), 0);
            return result;
        }
        WM_PAINT | WM_PRINTCLIENT => {
            let painted = in_window(GetAncestor(hwnd, GA_ROOT), || {
                HOST.with(|slot| {
                    let Ok(host) = slot.try_borrow() else {
                        return false;
                    };
                    let Some(host) = host.as_ref() else {
                        return false;
                    };
                    let Some(index) = (GetDlgCtrlID(hwnd) as usize).checked_sub(100) else {
                        return false;
                    };
                    let Some(item) = host.ui.items.get(index) else {
                        return false;
                    };
                    let mut paint = PAINTSTRUCT::default();
                    let dc = if message == WM_PAINT {
                        BeginPaint(hwnd, &mut paint)
                    } else {
                        wp as HDC
                    };
                    if !dc.is_null() {
                        draw(host, hwnd, index, item, dc);
                    }
                    if message == WM_PAINT {
                        EndPaint(hwnd, &paint);
                    }
                    true
                })
            })
            .unwrap_or(false);
            if painted {
                return 0;
            }
            // The system paint would show the light system face for a frame.
            if message == WM_PAINT && repaint::missed(hwnd) {
                ValidateRect(hwnd, null());
                return 0;
            }
        }
        _ => {}
    }
    editing::DefSubclassProc(hwnd, message, wp, lp)
}

unsafe fn keyboard_focus(hwnd: HWND) -> bool {
    GetFocus() == hwnd && SendMessageW(hwnd, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0
}

unsafe fn draw(host: &Host, hwnd: HWND, index: usize, item: &Item, dc: HDC) {
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let saved = SaveDC(dc);
    let px = |size| host.px(size);
    let background = button_background(&host.ui, index);
    host.backdrop(dc, area, index, index);
    let dim = if IsWindowEnabled(hwnd) == 0 { 0.4 } else { 1. };
    items::blended(dc, area, host.ui.item_opacity(index) * dim, |dc| {
        parts(host, hwnd, index, item, dc, area, background);
    });
    // A look with its own focus edge replaces the ring.
    let own = host.ui.is_segment(index) && host.ui.painted(index).is_some_and(|look| look.own_ring);
    if !own && keyboard_focus(hwnd) {
        focus_ring(dc, area, px(2), px(8), host.ui.theme.ink(Style::Accent));
    }
    RestoreDC(dc, saved);
}

/// The icon and the name that a view puts on a segment. The button's window
/// hides what the parent draws there, so the button draws them.
unsafe fn segment_overlays(host: &Host, dc: HDC, index: usize, item: &Item) {
    let origin = [host.px(item.rect[0]), host.px(item.rect[1])];
    SetBkMode(dc, TRANSPARENT as i32);
    host.paint_items(dc, items::on_segment(&host.ui, index).into_iter(), origin);
}

unsafe fn parts(
    host: &Host,
    hwnd: HWND,
    index: usize,
    item: &Item,
    dc: HDC,
    area: RECT,
    background: Fill,
) {
    let px = |size| host.px(size);
    let chosen = host.ui.look_accent(index);
    let accent = chosen.map_or(host.ui.theme.fill(Fill::Blue), |(fill, _)| fill);
    let accent = Fill::Rgb(accent);
    let border = Fill::Rgb(host.ui.theme.fill(Fill::Outline));
    let (track, off_knob) = host.ui.theme.switch_off();
    // A translucent or gradient box behind the control has no flat color.
    let patterned = matches!(background, Fill::Gradient(_))
        || backing(&host.ui, index, index).is_some_and(|(j, ..)| host.ui.item_opacity(j) < 1.);
    let rounded = |dc, rect, radius, fill: Fill| {
        if host.smooth() {
            looks::shape(dc, rect, radius, Some(fill.rgb()), None);
        } else {
            rounded(dc, rect, radius, host.brush(fill));
        }
    };
    let center = area.bottom / 2;
    let mut label = area;
    let rect = |left, top, width, height| RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    };

    match item.kind {
        Kind::Switch(_) => {
            let on = SendMessageW(hwnd, BM_GETCHECK, 0, 0) != 0;
            let [left, width] = switch_track(area.right - area.left, px(38), px(4));
            let height = px(20);
            let top = center - height / 2;
            rounded(
                dc,
                rect(left, top, width, height),
                height / 2,
                if on { accent } else { Fill::Rgb(track) },
            );
            let knob = px(14);
            let knob_x = if on {
                left + width - knob - px(3)
            } else {
                left + px(3)
            };
            let knob_top = center - knob / 2;
            let primary = host.ui.theme.button_colors(Button::Primary);
            let mark = chosen.or(primary).map(|(_, mark)| mark);
            let fill = match (on, mark) {
                (true, Some(mark)) => Fill::Rgb(mark),
                (true, None) => Fill::Rgb(host.ui.theme.fill(Fill::Card)),
                (false, _) => Fill::Rgb(off_knob),
            };
            rounded(dc, rect(knob_x, knob_top, knob, knob), knob / 2, fill);
        }
        Kind::Radio { .. } if host.ui.is_segment(index) => {
            let Some(look) = host.ui.painted(index) else {
                return;
            };
            let held = Held {
                hovered: IsWindowEnabled(hwnd) != 0 && host.hovered.contains(&hwnd),
                pressed: SendMessageW(hwnd, BM_GETSTATE, 0, 0) & BST_PUSHED as isize != 0,
                focused: keyboard_focus(hwnd),
            };
            host.draw_look(dc, area, &item.text, Button::Normal, &look, held);
            segment_overlays(host, dc, index, item);
            return;
        }
        Kind::Check(_) | Kind::Radio { .. } => {
            let state = SendMessageW(hwnd, BM_GETCHECK, 0, 0);
            let selected = state != 0;
            let radio = matches!(item.kind, Kind::Radio { .. });
            let left = px(4);
            let edge = px(16);
            let top = center - edge / 2;
            let corner = if radio { edge / 2 } else { px(4) };
            let own = host.ui.look_box(index).filter(|_| !selected);
            let (thin, corner) = if own.is_some() {
                (px(1), px(5))
            } else {
                (px(2), corner)
            };
            let border = own.map_or(border, |(_, line)| Fill::Rgb(line));
            let background = own.map_or(background, |(fill, _)| Fill::Rgb(fill));
            let patterned = patterned && own.is_none();
            rounded(
                dc,
                rect(left, top, edge, edge),
                corner,
                if selected { accent } else { border },
            );
            let inner = rect(left + thin, top + thin, edge - 2 * thin, edge - 2 * thin);
            if radio || !selected {
                let radius = (corner - thin).max(1);
                if patterned {
                    // Show the gradient inside the outline, not a flat color.
                    let clip = CreateRoundRectRgn(
                        inner.left,
                        inner.top,
                        inner.right,
                        inner.bottom,
                        radius * 2,
                        radius * 2,
                    );
                    let kept = SaveDC(dc);
                    ExtSelectClipRgn(dc, clip, RGN_AND);
                    host.backdrop(dc, inner, index, index);
                    RestoreDC(dc, kept);
                    DeleteObject(clip);
                } else {
                    rounded(dc, inner, radius, background);
                }
            }
            if radio && selected {
                let dot = px(8);
                rounded(
                    dc,
                    rect(left + (edge - dot) / 2, top + (edge - dot) / 2, dot, dot),
                    dot / 2,
                    accent,
                );
            } else if selected {
                let ink = chosen
                    .or(host.ui.theme.button_colors(Button::Primary))
                    .map_or(Style::White.rgb(), |(_, mark)| mark);
                let pen = CreatePen(PS_SOLID, px(2), rgb(ink));
                if !pen.is_null() {
                    let previous = SelectObject(dc, pen);
                    if state == BST_INDETERMINATE as isize {
                        MoveToEx(dc, left + px(4), top + px(8), null_mut());
                        LineTo(dc, left + px(12), top + px(8));
                    } else {
                        MoveToEx(dc, left + px(4), top + px(8), null_mut());
                        LineTo(dc, left + px(7), top + px(11));
                        LineTo(dc, left + px(12), top + px(5));
                    }
                    SelectObject(dc, previous);
                    DeleteObject(pen);
                }
            }
            label.left = left + edge + px(8);
        }
        Kind::Range(_) => {
            let mut thumb = RECT::default();
            let mut channel = RECT::default();
            SendMessageW(hwnd, TBM_GETTHUMBRECT, 0, &raw mut thumb as isize);
            SendMessageW(hwnd, TBM_GETCHANNELRECT, 0, &raw mut channel as isize);
            let x = ((thumb.left + thumb.right) / 2)
                .clamp(channel.left, channel.right.max(channel.left));
            let top = center - px(2);
            rounded(
                dc,
                rect(channel.left, top, channel.right - channel.left, px(4)),
                px(2),
                border,
            );
            rounded(
                dc,
                rect(channel.left, top, x - channel.left, px(4)),
                px(2),
                accent,
            );
            let d = px(16);
            rounded(dc, rect(x - d / 2, center - d / 2, d, d), d / 2, accent);
        }
        _ => {}
    }

    if matches!(item.kind, Kind::Check(_) | Kind::Radio { .. }) {
        SelectObject(dc, host.font(Style::Body));
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, rgb(host.ui.theme.ink(Style::Body)));
        DrawTextW(
            dc,
            wide(&crate::fonts::drawable(&item.text)).as_ptr(),
            -1,
            &mut label,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
}

/// Where the track of a switch starts and how wide it is. A control that is
/// narrower than the track with its margin on both sides gives up the margin,
/// so that the round end is never cut off.
fn switch_track(room: i32, width: i32, margin: i32) -> [i32; 2] {
    let width = width.min(room);
    [margin.min((room - width) / 2), width]
}

#[cfg(test)]
mod track_tests {
    use super::switch_track;

    #[test]
    fn the_track_of_a_switch_stays_inside_its_control() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let px = |n: i32| (f64::from(n) * scale).round() as i32;
            for wide in [38, 40, 42, 46, 60] {
                let [left, width] = switch_track(px(wide), px(38), px(4));
                assert!(left >= 0 && left + width <= px(wide), "{scale} {wide}");
                assert_eq!(width, px(38), "{scale} {wide}");
            }
            assert_eq!(switch_track(px(60), px(38), px(4)), [px(4), px(38)]);
        }
    }
}
