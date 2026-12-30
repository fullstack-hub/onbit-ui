//! Faster GDI text output for fitting, single-line labels.
use super::*;

/// Metrics for the fixed faces held by one window. Row content and the
/// number of scrolled records never enter the key.
#[derive(Default)]
pub(super) struct Cache(RefCell<HashMap<HFONT, Option<Metrics>>>);
struct Metrics {
    height: i32,
    max_width: i32,
    // Only printable ASCII reaches this path. Allocate one page for each
    // leading character used, with slot zero reserved for a following NUL.
    pairs: [Option<Box<[i32; 96]>>; 95],
}

unsafe fn advances(dc: HDC, text: &[u16], out: &mut [i32]) -> bool {
    let count = out.len();
    let mut placement = GCP_RESULTSW {
        lStructSize: std::mem::size_of::<GCP_RESULTSW>() as u32,
        lpDx: out.as_mut_ptr(),
        nGlyphs: count as u32,
        ..Default::default()
    };
    GetCharacterPlacementW(
        dc,
        text.as_ptr(),
        count as i32,
        i32::MAX,
        &mut placement,
        GCP_USEKERNING,
    ) != 0
        && placement.nGlyphs == count as u32
}

impl Metrics {
    unsafe fn read(dc: HDC) -> Option<Self> {
        let mut metric = TEXTMETRICW::default();
        (GetTextMetricsW(dc, &mut metric) != 0).then(|| Self {
            height: metric.tmHeight,
            max_width: metric.tmMaxCharWidth,
            pairs: std::array::from_fn(|_| None),
        })
    }
}
impl Cache {
    pub(super) unsafe fn draw(&self, dc: HDC, font: HFONT, text: &[u16], rect: &RECT) -> bool {
        let mut dx = [0; 128];
        let Some((&0, chars)) = text.split_last() else {
            return false;
        };
        if chars.is_empty()
            || chars.len() > dx.len()
            || chars.iter().any(|c| !(32..=126).contains(c))
            || font.is_null()
        {
            return false;
        }
        let mut faces = self.0.borrow_mut();
        let Some(metrics) = faces.entry(font).or_insert_with(|| Metrics::read(dc)) else {
            return false;
        };
        let mut extent = SIZE::default();
        let available = rect.right.saturating_sub(rect.left);
        // The widest character gives a conservative fit check for wide
        // columns. Narrow columns still use the exact native extent.
        let worst = metrics.max_width.saturating_mul(chars.len() as i32);
        if (worst <= 0 || worst.saturating_add(4) > available)
            && (GetTextExtentPoint32W(dc, text.as_ptr(), chars.len() as i32, &mut extent) == 0
                || extent.cx.saturating_add(4) > available)
        {
            return false;
        }
        // GCP_USEKERNING applies pair spacing. Learn it from actual runs
        // rather than font tables, including the final character before NUL.
        let slots = &mut dx[..chars.len()];
        const UNKNOWN: i32 = i32::MIN;
        let pair_index = |pair: &[u16]| {
            (
                usize::from(pair[0] - 32),
                usize::from(pair[1].saturating_sub(31)),
            )
        };
        let known = text.windows(2).zip(slots.iter_mut()).all(|(pair, x)| {
            let (lead, next) = pair_index(pair);
            let Some(page) = &metrics.pairs[lead] else {
                return false;
            };
            *x = page[next];
            *x != UNKNOWN
        });
        if !known {
            if !advances(dc, text, slots) {
                return false;
            }
            for (pair, &x) in text.windows(2).zip(slots.iter()) {
                let (lead, next) = pair_index(pair);
                let page = metrics.pairs[lead].get_or_insert_with(|| Box::new([UNKNOWN; 96]));
                if page[next] == UNKNOWN {
                    page[next] = x;
                } else if page[next] != x {
                    faces.insert(font, None);
                    return false;
                }
            }
        }
        if slots.iter().map(|&n| i64::from(n)).sum::<i64>() + 4 > i64::from(available) {
            return false;
        }
        let y = rect.top + (rect.bottom - rect.top - metrics.height) / 2;
        ExtTextOutW(
            dc,
            rect.left,
            y,
            ETO_CLIPPED,
            rect,
            text.as_ptr(),
            chars.len() as u32,
            dx.as_ptr(),
        ) != 0
    }
}

/// The caller selects the font and color. Preserve GDI's spacing for
/// kerning pairs and let GDI link full-width glyphs without an explicit dx.
/// Keep complex scripts, mixed runs and ellipses on DrawTextW.
pub(super) unsafe fn draw(dc: HDC, text: &[u16], rect: &RECT, centered: bool) -> bool {
    let Some((&0, chars)) = text.split_last() else {
        return false;
    };
    let mut steps = [0; 128];
    if chars.is_empty() || chars.len() > steps.len() {
        return false;
    }
    let latin = chars.iter().all(|&c| matches!(c, 32..=126 | 0x2022));
    if !latin
        && !(centered
            && chars
                .iter()
                .all(|&c| matches!(c, 32 | 48..=57 | 0x4e00..=0x9fff | 0xac00..=0xd7a3)))
    {
        return false;
    }
    let width = rect.right.saturating_sub(rect.left);
    let mut size = SIZE::default();
    if GetTextExtentPoint32W(dc, text.as_ptr(), chars.len() as i32, &mut size) == 0
        || size.cx.saturating_add(4) > width
    {
        return false;
    }
    let dx = if latin {
        let slots = &mut steps[..chars.len()];
        if !advances(dc, text, slots) {
            return false;
        }
        size.cx = slots.iter().sum();
        if size.cx.saturating_add(4) > width {
            return false;
        }
        slots.as_ptr()
    } else {
        null()
    };
    let offset = if centered { (width - size.cx) / 2 } else { 0 };
    ExtTextOutW(
        dc,
        rect.left + offset,
        rect.top + (rect.bottom - rect.top - size.cy) / 2,
        ETO_CLIPPED,
        rect,
        text.as_ptr(),
        chars.len() as u32,
        dx,
    ) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_labels_match_native_drawing_and_complex_labels_fall_back() {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, 400, 48);
            let old_bitmap = SelectObject(dc, bitmap);
            // Read the entire bitmap at once, without a GDI round-trip per pixel.
            let pixels = || {
                let mut data = vec![0u32; 400 * 48];
                let mut info = BITMAPINFO::default();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = 400;
                info.bmiHeader.biHeight = -48;
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                SelectObject(dc, old_bitmap);
                assert_eq!(
                    GetDIBits(
                        dc,
                        bitmap,
                        0,
                        48,
                        data.as_mut_ptr().cast(),
                        &mut info,
                        DIB_RGB_COLORS
                    ),
                    48
                );
                SelectObject(dc, bitmap);
                for px in &mut data {
                    *px &= 0xffffff;
                }
                data
            };
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0);
            let all = RECT {
                left: 0,
                top: 0,
                right: 400,
                bottom: 48,
            };
            for (family_index, family) in [w!("Segoe UI"), w!("Malgun Gothic"), w!("Consolas")]
                .into_iter()
                .enumerate()
            {
                for (size, weight) in [(12, 400), (20, 400), (20, 600)] {
                    let font = CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, 5, 0, family);
                    let old_font = SelectObject(dc, font);
                    let cache = Cache::default();
                    for text in [
                        "Item 00001   •   Record 00001",
                        "English 123",
                        "abc 0123456789 / #()",
                        "To. Wa 5:31 pm",
                        "Mixed widths fi ffi fl",
                        "~ A~ ~A",
                        "A ",
                        "A",
                        "12,345.67 KB",
                        "AVATAR WAVY TOY WA",
                        "WAVY AVATAR TOY WA",
                        "AVATAR WAVY TOY WA",
                        "one two three four five six seven eight",
                        "한글 테스트",
                        "횟수 653",
                        "保存 12",
                        "새로고침 9",
                        "9초 전 갱신",
                        "data 0123 한글",
                        "متن عربي",
                        "😀",
                        "e\u{301}",
                        "",
                    ] {
                        let units = wide(text);
                        let mut extent = SIZE::default();
                        GetTextExtentPoint32W(
                            dc,
                            units.as_ptr(),
                            units.len() as i32 - 1,
                            &mut extent,
                        );
                        for (width, height) in [
                            (35, 16),
                            (extent.cx + 3, 24),
                            (extent.cx + 4, 32),
                            (extent.cx + 5, 40),
                            (380, 32),
                        ] {
                            let mut rect = RECT {
                                left: 3,
                                top: 3,
                                right: (3 + width).min(390),
                                bottom: 3 + height,
                            };
                            FillRect(dc, &all, GetStockObject(WHITE_BRUSH) as _);
                            DrawTextW(
                                dc,
                                units.as_ptr(),
                                -1,
                                &mut rect,
                                DT_LEFT
                                    | DT_SINGLELINE
                                    | DT_VCENTER
                                    | DT_END_ELLIPSIS
                                    | DT_NOPREFIX,
                            );
                            let expected = pixels();
                            FillRect(dc, &all, GetStockObject(WHITE_BRUSH) as _);
                            let direct = draw(dc, &units, &rect, true);
                            if direct {
                                let actual = pixels();
                                FillRect(dc, &all, GetStockObject(WHITE_BRUSH) as _);
                                DrawTextW(
                                    dc,
                                    units.as_ptr(),
                                    -1,
                                    &mut rect,
                                    DT_CENTER
                                        | DT_SINGLELINE
                                        | DT_VCENTER
                                        | DT_END_ELLIPSIS
                                        | DT_NOPREFIX,
                                );
                                assert!(
                                    actual == pixels(),
                                    "centered {family_index} {size} {weight} {text} {width}"
                                );
                                FillRect(dc, &all, GetStockObject(WHITE_BRUSH) as _);
                            }
                            if matches!(text, "한글 테스트" | "AVATAR WAVY TOY WA") && width == 380
                            {
                                assert!(direct);
                            }
                            if matches!(text, "data 0123 한글" | "😀" | "متن عربي" | "e\u{301}")
                            {
                                assert!(!direct);
                            }
                            let cached = cache.draw(dc, font, &units, &rect);
                            if text == "English 123" && width == 380 {
                                assert!(cached);
                            }
                            let fast = cached || draw(dc, &units, &rect, false);
                            if !fast {
                                DrawTextW(
                                    dc,
                                    units.as_ptr(),
                                    -1,
                                    &mut rect,
                                    DT_LEFT
                                        | DT_SINGLELINE
                                        | DT_VCENTER
                                        | DT_END_ELLIPSIS
                                        | DT_NOPREFIX,
                                );
                            }
                            let got = pixels();
                            let differences = expected
                                .iter()
                                .zip(&got)
                                .enumerate()
                                .filter(|(_, (a, b))| a != b)
                                .map(|(i, _)| (i % 400, i / 400))
                                .collect::<Vec<_>>();
                            assert!(
                                differences.is_empty(),
                                "family={family_index} text={text:?} size={size} weight={weight} width={width} height={height} fast={fast} count={} first={:?}",
                                differences.len(),
                                differences.first()
                            );
                            if text == "English 123" && width == 380 {
                                assert!(fast);
                            }
                            if matches!(text, "한글 테스트" | "متن عربي" | "😀" | "e\u{301}")
                            {
                                assert!(!fast);
                            }
                        }
                    }
                    SelectObject(dc, old_font);
                    DeleteObject(font);
                }
            }
            SelectObject(dc, old_bitmap);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}
