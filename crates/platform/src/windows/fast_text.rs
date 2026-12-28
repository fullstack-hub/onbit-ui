//! Faster GDI text output for fitting, single-line labels.
use super::*;

/// The caller selects the font and color. Complex scripts, controls, centered
/// or truncated text remain on DrawTextW so its layout rules are preserved.
pub(super) unsafe fn draw(dc: HDC, text: &[u16], rect: &RECT) -> bool {
    if text.is_empty()
        || text[..text.len() - 1]
            .iter()
            .any(|&c| !(32..=126).contains(&c) && c != 0x2022)
    {
        return false;
    }
    let mut extent = SIZE::default();
    if GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut extent) == 0
        || extent.cx.saturating_add(4) > rect.right.saturating_sub(rect.left)
    {
        return false;
    }
    let mut metric = TEXTMETRICW::default();
    if GetTextMetricsW(dc, &mut metric) == 0 {
        return false;
    }
    let top = rect.top + (rect.bottom - rect.top - metric.tmHeight) / 2;
    let count = text.len() - 1;
    let mut advances = vec![0; count];
    let mut placement = GCP_RESULTSW {
        lStructSize: std::mem::size_of::<GCP_RESULTSW>() as u32,
        lpDx: advances.as_mut_ptr(),
        nGlyphs: count as u32,
        ..Default::default()
    };
    if GetCharacterPlacementW(
        dc,
        text.as_ptr(),
        count as i32,
        i32::MAX,
        &mut placement,
        GCP_USEKERNING,
    ) == 0
        || placement.nGlyphs != count as u32
    {
        return false;
    }
    let width = i64::from(rect.right) - i64::from(rect.left);
    if advances
        .iter()
        .map(|&advance| i64::from(advance))
        .sum::<i64>()
        + 4
        > width
    {
        return false;
    }
    ExtTextOutW(
        dc,
        rect.left,
        top,
        ETO_CLIPPED,
        rect,
        text.as_ptr(),
        text.len() as u32 - 1,
        advances.as_ptr(),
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
                    for text in [
                        "Item 00001   •   Record 00001",
                        "English 123",
                        "AVATAR WAVY TOY WA",
                        "one two three four five six seven eight",
                        "한글 테스트",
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
                            let expected = (0..48)
                                .flat_map(|y| (0..400).map(move |x| GetPixel(dc, x, y)))
                                .collect::<Vec<_>>();
                            FillRect(dc, &all, GetStockObject(WHITE_BRUSH) as _);
                            let fast = draw(dc, &units, &rect);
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
                            let got = (0..48)
                                .flat_map(|y| (0..400).map(move |x| GetPixel(dc, x, y)))
                                .collect::<Vec<_>>();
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
