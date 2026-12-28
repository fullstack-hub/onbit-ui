//! The clipboard's device independent bitmap with an alpha channel.
use onbit_core::media::Raster;

const HEADER: usize = 124; // BITMAPV5HEADER
const BITFIELDS: u32 = 3;
const MASKS: [u32; 4] = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];

/// A bottom-up 32 bit BGRA image with straight alpha, as `CF_DIBV5` expects.
pub(crate) fn encode(raster: &Raster) -> Vec<u8> {
    let (width, height) = raster.dimensions();
    let mut data = vec![0; HEADER];
    let mut put = |at: usize, value: u32| data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    put(0, HEADER as u32);
    put(4, width as u32);
    put(8, height as u32);
    put(12, 1 | (32 << 16)); // one plane, 32 bits
    put(16, BITFIELDS);
    put(20, (width * height * 4) as u32);
    for (index, mask) in MASKS.into_iter().enumerate() {
        put(40 + index * 4, mask);
    }
    put(56, 0x7352_4742); // LCS_sRGB
    put(108, 4); // LCS_GM_IMAGES
    for row in raster.rgba().chunks_exact(width * 4).rev() {
        for &[r, g, b, a] in row.as_chunks::<4>().0 {
            data.extend([b, g, r, a]);
        }
    }
    data
}

/// Reads a 32 bit image that carries an alpha mask. None sends the caller to
/// the system's bitmap conversion, which handles every other layout.
pub(crate) fn decode(data: &[u8]) -> Option<Raster> {
    let word = |at: usize| {
        data.get(at..at + 4)
            .map(|bytes| u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    };
    let header = word(0)? as usize;
    let width = usize::try_from(word(4)? as i32).ok()?;
    let signed_height = word(8)? as i32;
    let height = signed_height.unsigned_abs() as usize;
    let compression = word(16)?;
    if header < 108
        || word(12)? >> 16 != 32
        || !(compression == 0 || compression == BITFIELDS)
        || [word(40)?, word(44)?, word(48)?, word(52)?] != MASKS
        || width == 0
        || height == 0
        || width > 8192
        || height > 8192
    {
        return None;
    }
    let length = width * height * 4;
    // Some producers repeat the color masks between the header and the pixels.
    let repeated = data.len() >= header + 12 + length
        && [word(header)?, word(header + 4)?, word(header + 8)?] == [MASKS[0], MASKS[1], MASKS[2]];
    let start = header + if repeated { 12 } else { 0 };
    let pixels = data.get(start..start.checked_add(length)?)?;
    let mut rgba = Vec::with_capacity(length);
    let rows = pixels.chunks_exact(width * 4);
    let mut add = |row: &[u8]| {
        for &[b, g, r, a] in row.as_chunks::<4>().0 {
            rgba.extend([r, g, b, a]);
        }
    };
    if signed_height > 0 {
        rows.rev().for_each(&mut add);
    } else {
        rows.for_each(&mut add);
    }
    // An all zero channel means that the producer never filled it.
    if rgba.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
        rgba.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|pixel| pixel[3] = 255);
    }
    Raster::from_rgba(width, height, rgba).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Raster {
        let pixels = vec![255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 10, 20, 30, 40];
        Raster::from_rgba(2, 2, pixels).expect("raster")
    }

    #[test]
    fn an_image_with_alpha_round_trips() {
        let raster = sample();
        let mut data = encode(&raster);
        assert_eq!(data.len(), HEADER + 16);
        // Bottom row first, in blue, green, red, alpha order.
        assert_eq!(&data[HEADER..HEADER + 4], [255, 0, 0, 0]);
        assert_eq!(decode(&data).expect("image").rgba(), raster.rgba());
        let repeated: Vec<u8> = MASKS[..3].iter().flat_map(|m| m.to_le_bytes()).collect();
        data.splice(HEADER..HEADER, repeated);
        assert_eq!(decode(&data).expect("image").rgba(), raster.rgba());
    }

    #[test]
    fn other_layouts_are_left_to_the_system() {
        let data = encode(&sample());
        let mut no_alpha = data.clone();
        no_alpha[52..56].fill(0);
        assert!(decode(&no_alpha).is_none());
        assert!(decode(&data[..data.len() - 1]).is_none());
        assert!(decode(&[40, 0, 0, 0]).is_none());
    }
}
