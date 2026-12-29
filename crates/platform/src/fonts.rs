//! Application font files, and text measured with the fonts that draw it.
//! Call these on the application's UI thread.
use onbit_core::{Style, family_names, text};
use std::path::Path;

#[cfg(target_os = "linux")]
#[path = "fonts/linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "fonts/mac.rs"]
mod os;
#[cfg(windows)]
#[path = "fonts/windows.rs"]
mod os;

pub(crate) use os::*;

/// Make the fonts of a TrueType or OpenType file available to this process and
/// return their family names for `Font::family`. Load a file before its family
/// is first drawn, and keep it in place while the application runs.
pub fn load(path: impl AsRef<Path>) -> Result<Vec<String>, String> {
    let path = path.as_ref();
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    // Win32 GDI selects a face by its legacy family name.
    let names = family_names(&data, !cfg!(windows));
    if names.is_empty() {
        return Err(format!("{}: 글꼴 파일이 아닙니다.", path.display()));
    }
    os::register(path)?;
    Ok(names)
}

/// The logical width and height a text item needs to show `text` in this style
/// without truncation. Explicit newlines start new lines.
pub fn measure(text: &str, style: Style) -> (i32, i32) {
    let text = text.replace('\0', "");
    #[cfg(windows)]
    let text = drawable(&text).into_owned();
    os::measure(&text, style)
}

/// The width of a label, for lists that grow to their longest one.
pub(crate) fn label_width(text: &str, style: Style) -> i32 {
    measure(text, style).0
}

/// Add newlines so that no line is wider than `width` in this style, following
/// [`onbit_core::text::wrap`].
pub fn wrap(text: &str, style: Style, width: i32) -> String {
    text::wrap(text, f64::from(width), |line| {
        f64::from(measure(line, style).0)
    })
    .join("\n")
}

/// `text` as GDI should see it. A word joiner only says where a line may not
/// break, but GDI gives it an advance in fonts that lack it, which spreads out
/// every letter of a Korean sentence.
#[cfg(windows)]
pub(crate) fn drawable(text: &str) -> std::borrow::Cow<'_, str> {
    let hidden = ['\u{2060}', '\u{feff}'];
    if text.contains(hidden) {
        text.replace(hidden, "").into()
    } else {
        text.into()
    }
}

/// Whether two styles draw with the same font, whatever their colors.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn same_face(a: Style, b: Style) -> bool {
    let face = |style: Style| {
        style
            .custom_font()
            .map(|f| (f.size().to_bits(), f.face_weight(), f.face_family()))
    };
    a.font() == b.font() && face(a) == face(b)
}

/// GDI can link the intermediate Segoe UI faces to a non-Korean CJK font.
/// Use the same face for layout and paint, including mixed Korean/Latin labels.
#[cfg(any(windows, test))]
pub(crate) fn use_malgun(style: Style, text: &str) -> bool {
    use onbit_core::{Family, Weight};
    let Some(font) = style.custom_font() else {
        return false;
    };
    font.face_family() == Family::System
        && matches!(font.face_weight(), Weight::MEDIUM | Weight::SEMIBOLD)
        && text.chars().any(|c| {
            matches!(c,
            '\u{1100}'..='\u{11ff}' | '\u{3131}'..='\u{318e}' | '\u{a960}'..='\u{a97f}'
                | '\u{ac00}'..='\u{d7a3}' | '\u{d7b0}'..='\u{d7ff}')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Font, Weight};

    #[test]
    fn windows_middle_weights_use_malgun_only_for_system_hangul() {
        for weight in [Weight::MEDIUM, Weight::SEMIBOLD] {
            let font = Font::new(14.).weight(weight);
            let style = Style::Custom(font);
            for label in ["프로필 추가", "가로", "USB 기기", "ㄱ", "가"] {
                assert!(use_malgun(style, label));
            }
            assert!(!use_malgun(style, "Add profile"));
            assert!(!use_malgun(style, "入力"));
            assert!(!use_malgun(Style::Custom(font.monospace()), "가로"));
            assert!(!use_malgun(Style::Custom(font.family("Other")), "가로"));
        }
        for weight in [Weight::REGULAR, Weight::BOLD] {
            assert!(!use_malgun(
                Style::Custom(Font::new(14.).weight(weight)),
                "가로"
            ));
        }
    }

    fn sample(size: f64) -> Style {
        // Without a window the system's DPI counts, which changes when a test
        // on another thread opens the first one.
        #[cfg(windows)]
        set_scale(1.);
        Style::Custom(Font::new(size))
    }

    #[test]
    fn size_weight_and_family_change_the_measured_text() {
        let text = "Onbit 글꼴 🎉 iiiWWW";
        let (w, h) = measure(text, sample(14.));
        assert!(w > 40 && h >= 14, "{w} {h}");
        let large = measure(text, sample(28.));
        assert!(large.0 > w * 3 / 2 && large.1 > h);
        let bold = Font::new(28.).weight(Weight::BOLD);
        assert!(measure(text, Style::Custom(bold)).0 > large.0);
        let mono = Style::Custom(Font::new(14.).monospace());
        assert_eq!(measure("iiii", mono), measure("WWWW", mono));
        assert!(measure("iiii", sample(14.)).0 < measure("WWWW", sample(14.)).0);
        // The five fixed sizes are measured too.
        assert!(measure(text, Style::Title).0 > measure(text, Style::Small).0);
        assert!(measure("a\nb\nc", sample(14.)).1 >= h * 2);
    }

    #[test]
    fn wrapped_lines_fit_the_font_that_draws_them() {
        let text = "안녕하세요 반갑습니다. 👨‍👩‍👧 Onbit wraps mixed text 🎉 정확하게 나눕니다.";
        for style in [sample(11.5), sample(22.), Style::Body, Style::Heading] {
            let wrapped = wrap(text, style, 160);
            assert!(wrapped.lines().count() > 1);
            assert!(wrapped.lines().all(|line| measure(line, style).0 <= 160));
            assert!(measure(&wrapped, style).0 <= 160);
            assert_eq!(wrapped.replace(['\n', ' '], ""), text.replace(' ', ""));
        }
    }

    // Flit keeps Korean words together with U+2060.
    #[test]
    fn a_word_joiner_takes_no_room() {
        let font = sample(13.);
        let joined = "비\u{2060}워\u{2060}서 저\u{2060}장";
        assert_eq!(measure(joined, font), measure("비워서 저장", font));
    }

    #[test]
    fn rejects_files_that_are_not_fonts() {
        assert!(load("/no/such/font.ttf").is_err());
        assert!(load(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).is_err());
    }
}
