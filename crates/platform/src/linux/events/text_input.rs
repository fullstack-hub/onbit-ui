//! The caret area for the candidate window, the selection inside a composition,
//! the layout text of a key and consecutive clicks.
use super::*;
use crate::text_input::{Clicks, char_byte, key_text};
use std::ops::Range;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_im_context_set_cursor_location(context: Ptr, area: *const [i32; 4]);
    fn gtk_settings_get_default() -> Ptr;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_keyval(event: Ptr, keyval: *mut u32) -> i32;
    fn gdk_event_get_time(event: Ptr) -> u32;
    fn gdk_keyval_to_unicode(keyval: u32) -> u32;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_get(object: Ptr, first: *const c_char, ...);
}
#[link(name = "pango-1.0")]
unsafe extern "C" {
    fn pango_attr_list_get_iterator(list: Ptr) -> Ptr;
    fn pango_attr_list_unref(list: Ptr);
    fn pango_attr_iterator_get(iterator: Ptr, kind: i32) -> Ptr;
    fn pango_attr_iterator_range(iterator: Ptr, start: *mut i32, end: *mut i32);
    fn pango_attr_iterator_next(iterator: Ptr) -> i32;
    fn pango_attr_iterator_destroy(iterator: Ptr);
}

#[derive(Default)]
pub(super) struct State {
    clicks: Clicks,
    area: Option<[i32; 4]>,
}

impl State {
    /// Set the location again when the context regains its window.
    pub(super) fn forget_area(&mut self) {
        self.area = None;
    }
}

/// GDK keeps the key value the layout gives, whatever Control, Alt or Super do.
pub(super) unsafe fn key_value(event: Ptr) -> Option<String> {
    let mut keyval = 0;
    if gdk_event_get_keyval(event, &mut keyval) == 0 {
        return None;
    }
    let c = dead(keyval).or_else(|| char::from_u32(gdk_keyval_to_unicode(keyval)))?;
    key_text(c.encode_utf8(&mut [0; 4])).map(String::from)
}

/// The spacing accent of the common dead keys, as Windows reports them.
fn dead(keyval: u32) -> Option<char> {
    // GDK_KEY_dead_grave (0xfe50) to GDK_KEY_dead_ogonek (0xfe5c).
    const ACCENTS: [char; 13] = [
        '`', '´', '^', '~', '¯', '˘', '˙', '¨', '˚', '˝', 'ˇ', '¸', '˛',
    ];
    ACCENTS.get(keyval.checked_sub(0xfe50)? as usize).copied()
}

pub(super) unsafe fn click_count(state: &mut State, event: Ptr, button: u8, at: (f64, f64)) -> u32 {
    let (mut time, mut distance) = (400i32, 5i32);
    let settings = gtk_settings_get_default();
    if !settings.is_null() {
        g_object_get(
            settings,
            c"gtk-double-click-time".as_ptr(),
            &mut time as *mut i32,
            c"gtk-double-click-distance".as_ptr(),
            &mut distance as *mut i32,
            std::ptr::null::<c_char>(),
        );
    }
    let distance = distance.max(0) as u32;
    state.clicks.press(
        button,
        gdk_event_get_time(event),
        (at.0.round() as i32, at.1.round() as i32),
        time.max(0) as u32,
        (distance, distance),
    )
}

/// The composed text and its caret, or the highlighted clause.
pub(super) unsafe fn preedit(im: Ptr) -> Option<(String, Range<usize>)> {
    let (mut text, mut attributes, mut cursor) = (null_mut(), null_mut::<c_void>(), 0i32);
    gtk_im_context_get_preedit_string(
        im,
        &mut text,
        (&mut attributes as *mut *mut c_void).cast(),
        (&mut cursor as *mut i32).cast(),
    );
    let value = (!text.is_null()).then(|| {
        let value = CStr::from_ptr(text).to_string_lossy().into_owned();
        g_free(text.cast());
        value
    });
    let highlighted = (!attributes.is_null()).then(|| {
        let range = highlight(attributes);
        pango_attr_list_unref(attributes);
        range
    });
    let value = value?;
    let selection = match highlighted.flatten() {
        Some(range) => boundary(&value, range.start)..boundary(&value, range.end),
        None => {
            let caret = char_byte(&value, cursor.max(0) as usize);
            caret..caret
        }
    };
    Some((value, selection))
}

/// Input methods mark the clause they convert with a background color.
unsafe fn highlight(attributes: Ptr) -> Option<Range<usize>> {
    const BACKGROUND: i32 = 10; // PANGO_ATTR_BACKGROUND
    let iterator = pango_attr_list_get_iterator(attributes);
    if iterator.is_null() {
        return None;
    }
    let mut found: Option<Range<usize>> = None;
    loop {
        if !pango_attr_iterator_get(iterator, BACKGROUND).is_null() {
            let (mut start, mut end) = (0, 0);
            pango_attr_iterator_range(iterator, &mut start, &mut end);
            let (start, end) = (start.max(0) as usize, end.max(0) as usize);
            found = Some(match found {
                Some(range) => range.start.min(start)..range.end.max(end),
                None => start..end,
            });
        }
        if pango_attr_iterator_next(iterator) == 0 {
            break;
        }
    }
    pango_attr_iterator_destroy(iterator);
    found
}

fn boundary(text: &str, byte: usize) -> usize {
    let mut byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}

pub(super) unsafe fn sync() {
    sync_raw_keyboard();
    let Some((window, im)) = INPUT.with(|s| s.borrow().as_ref().map(|i| (i.window, i.im))) else {
        return;
    };
    let Some(area) = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        Some(slot.as_ref()?.model.ime_cursor_area())
    }) else {
        return;
    };
    // The location is relative to the client window, which holds any header.
    let area = area.map(|[x, y, width, height]| {
        let (left, top) = chrome::content_offset(window);
        [x + left, y + top, width, height]
    });
    let previous = INPUT.with(|s| {
        s.borrow_mut()
            .as_mut()
            .map(|i| std::mem::replace(&mut i.text.area, area))
    });
    if previous.is_some_and(|previous| previous != area) {
        gtk_im_context_set_cursor_location(im, &area.unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_offsets_need_no_display() {
        unsafe {
            assert_eq!(gdk_keyval_to_unicode(0x63), u32::from('c'));
        }
        assert_eq!(dead(0xfe51), Some('´'));
        assert_eq!(dead(0xfe57), Some('¨'));
        assert_eq!(dead(0x63), None);
        assert_eq!(boundary("한a", 2), 0);
        assert_eq!(boundary("한a", usize::MAX), 4);
    }
}
