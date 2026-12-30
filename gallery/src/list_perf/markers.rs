//! Two small, opaque swatches in the first visible row. A desktop update
//! without the expected signature and a changed row is not a list frame.
pub(super) fn colors(row: usize) -> [u32; 2] {
    let channel = |shift: u32| (((row as u32 >> shift) & 31) << 3) + 4;
    [
        0xe70000 | channel(0) << 8 | channel(5),
        channel(10) << 16 | channel(15) << 8 | 0x17,
    ]
}

#[cfg(any(windows, test))]
pub(super) fn decode(line: &[u32]) -> Option<usize> {
    // Fractional DPI can blend the one or two pixels on the join.
    // Require two solid pixels inside each block, never infer a missing tag.
    for (i, pixel) in line.iter().enumerate() {
        let a = pixel & 0xffffff;
        if a >> 16 != 0xe7 || i + 5 >= line.len() || line[i + 1] & 0xffffff != a {
            continue;
        }
        for pair in line[i + 2..(i + 6).min(line.len())].windows(2) {
            let b = pair[0] & 0xffffff;
            if b & 255 != 0x17 || pair[1] & 0xffffff != b {
                continue;
            }
            let row = ((a >> 11) & 31)
                | ((a >> 3) & 31) << 5
                | ((b >> 19) & 31) << 10
                | ((b >> 11) & 31) << 15;
            if colors(row as usize) == [a, b] {
                return Some(row as usize);
            }
        }
    }
    None
}

#[test]
fn reads_scaled_rows_but_not_a_partial_update() {
    for row in 0..100000 {
        let [a, b] = colors(row);
        assert_eq!(decode(&[0, a, a, a, b, b, b, b, 0]), Some(row));
        assert_eq!(decode(&[0, a, a, a, 0, b, b, b, 0]), Some(row));
        assert_eq!(decode(&[0, a, a, a, 0, 0, 0, b, 0]), None);
    }
}
