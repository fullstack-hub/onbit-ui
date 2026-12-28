//! Distinct pointers for operations without an equivalent system resource.
//! Each bitmap is created on first use and shared by all windows.
use onbit_core::{Cursor, CursorImage, LineCap, LineJoin, VectorIcon, VectorPath, media::Raster};
use std::sync::OnceLock;

fn outlined(edge: VectorIcon, ink: VectorIcon, hotspot: [u32; 2]) -> Option<CursorImage> {
    let edge = edge.rasterize(72, 72, 0xffffff).ok()?;
    let ink = ink.rasterize(72, 72, 0).ok()?;
    let mut pixels = Vec::with_capacity(72 * 72 * 4);
    // Draw a black stroke over its wider white border on a transparent canvas.
    for (bg, fg) in edge
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(ink.rgba().as_chunks::<4>().0)
    {
        let black = u32::from(fg[3]);
        let white = (u32::from(bg[3]) * (255 - black) + 127) / 255;
        let alpha = white + black;
        let value = ((white * 255 + alpha / 2)
            .checked_div(alpha)
            .unwrap_or_default()) as u8;
        pixels.extend_from_slice(&[value, value, value, alpha as u8]);
    }
    CursorImage::new(Raster::from_rgba(72, 72, pixels).ok()?, [24, 24], hotspot)
}

macro_rules! stroke {
    ($path:expr, $width:expr) => {{
        const ICON: VectorIcon = VectorIcon {
            view_box: [0., 0., 24., 24.],
            paths: &[VectorPath::stroke(
                $path,
                $width,
                LineCap::Round,
                LineJoin::Round,
            )],
        };
        ICON
    }};
}

macro_rules! pointer {
    ($path:expr, $hotspot:expr) => {{
        static IMAGE: OnceLock<Option<CursorImage>> = OnceLock::new();
        IMAGE
            .get_or_init(|| outlined(stroke!($path, 3.6), stroke!($path, 1.7), $hotspot))
            .as_ref()
    }};
}

pub(crate) fn alternative(shape: Cursor) -> Option<&'static CursorImage> {
    use Cursor::*;
    match shape {
        Move => pointer!(
            "M12 2V22 M2 12H22 M9 5L12 2L15 5 M9 19L12 22L15 19 M5 9L2 12L5 15 M19 9L22 12L19 15",
            [12, 12]
        ),
        VerticalText => pointer!("M3 9V15 M21 9V15 M3 12H21", [12, 12]),
        Copy => pointer!(
            "M3 2L3 16L7 12L10 19L13 18L10 11L15 11Z M18 14V22 M14 18H22",
            [3, 2]
        ),
        Alias => pointer!(
            "M3 2V16L7 12L10 19L13 18L10 11H15Z M15 20L22 13 M16 13H22V19",
            [3, 2]
        ),
        ContextMenu => pointer!(
            "M3 2V16L7 12L10 19L13 18L10 11H15Z M16 14H22 M16 17H22 M16 20H22",
            [3, 2]
        ),
        Help => pointer!(
            "M3 2V16L7 12L10 19L13 18L10 11H15Z M15 6C15 2 22 2 22 6C22 9 18.5 9 18.5 12 M18.5 16V16.4",
            [3, 2]
        ),
        Wait => pointer!(
            "M5 3H19 M5 21H19 M7 3V6C7 9 11 10 12 12C13 14 17 15 17 18V21 M17 3V6C17 9 13 10 12 12C11 14 7 15 7 18V21 M10 18L12 16L14 18Z",
            [12, 12]
        ),
        Progress => pointer!(
            "M3 2V16L7 12L10 19L13 18L10 11H15Z M21.5 16A4 4 0 1 1 17 13",
            [3, 2]
        ),
        ResizeUp => pointer!("M12 3V20 M7 8L12 3L17 8 M7 20H17", [12, 3]),
        ResizeDown => pointer!("M12 21V4 M7 16L12 21L17 16 M7 4H17", [12, 21]),
        ResizeLeft => pointer!("M3 12H20 M8 7L3 12L8 17 M20 7V17", [3, 12]),
        ResizeRight => pointer!("M21 12H4 M16 7L21 12L16 17 M4 7V17", [21, 12]),
        _ => None,
    }
}

#[test]
fn pointer_alternatives_are_distinct_outlined_and_reused() {
    use Cursor::*;
    let mut seen = Vec::new();
    for shape in [
        Move,
        VerticalText,
        Copy,
        Alias,
        ContextMenu,
        Help,
        Wait,
        Progress,
        ResizeUp,
        ResizeDown,
        ResizeLeft,
        ResizeRight,
    ] {
        let image = alternative(shape).unwrap();
        assert!(std::ptr::eq(image, alternative(shape).unwrap()));
        let pixels = image.raster().rgba();
        for needed in [[255, 255, 255, 255], [0, 0, 0, 255], [0, 0, 0, 0]] {
            assert!(
                pixels.as_chunks::<4>().0.contains(&needed),
                "{shape:?} {needed:?}"
            );
        }
        assert!(!seen.contains(&pixels));
        seen.push(pixels);
    }
    assert!(alternative(Hidden).is_none());
}
