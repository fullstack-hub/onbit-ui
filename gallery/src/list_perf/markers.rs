//! Two small, opaque swatches in the first visible row. A desktop update
//! without the expected signature and a changed row is not a list frame.
pub(super) fn colors(row: usize) -> [u32; 2] {
    let channel = |shift: u32| (((row as u32 >> shift) & 31) << 3) + 4;
    [
        0xe70000 | channel(0) << 8 | channel(5),
        channel(10) << 16 | channel(15) << 8 | 0x17,
    ]
}

pub(super) fn decode(line: &[u32]) -> Option<usize> {
    for pair in line.windows(6) {
        let a = pair[0] & 0xffffff;
        let b = pair[5] & 0xffffff;
        if a >> 16 != 0xe7 || b & 255 != 0x17 {
            continue;
        }
        let row = ((a >> 11) & 31)
            | ((a >> 3) & 31) << 5
            | ((b >> 19) & 31) << 10
            | ((b >> 11) & 31) << 15;
        if colors(row as usize) == [a, b]
            && pair[1..3].iter().all(|p| p & 0xffffff == a)
            && pair[3..5].iter().all(|p| p & 0xffffff == b)
        {
            return Some(row as usize);
        }
    }
    None
}

#[test]
fn reads_scaled_rows_but_not_a_partial_update() {
    for row in 0..100000 {
        let [a, b] = colors(row);
        assert_eq!(decode(&[0, a, a, a, b, b, b, b, 0]), Some(row));
        assert_eq!(decode(&[0, a, a, a, 0, b, b, b, 0]), None);
    }
}
