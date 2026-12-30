//! Application font files, and text measured with the fonts that draw it.
//! Call these on the application's UI thread.
use onbit_core::{Style, family_names, text};
use std::{
    borrow::Cow,
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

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
    // Loading a face also changes fallback metrics on other UI threads.
    FONT_REVISION.fetch_add(1, Ordering::Relaxed);
    Ok(names)
}

static FONT_REVISION: AtomicUsize = AtomicUsize::new(0);

// Keep the built-in and custom font selection paths distinct. In particular,
// a custom font's exact point size and weight cannot be recovered from font().
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    BuiltIn((i32, bool, bool)),
    Custom(u64, onbit_core::Weight, onbit_core::Family),
}

fn face(style: Style) -> Face {
    match style.custom_font() {
        Some(f) => Face::Custom(f.size().to_bits(), f.face_weight(), f.face_family()),
        None => Face::BuiltIn(style.font()),
    }
}

type Context = (usize, u64);

fn context() -> Context {
    #[cfg(target_os = "macos")]
    let native = 0;
    #[cfg(not(target_os = "macos"))]
    let native = os::metrics_context();
    (FONT_REVISION.load(Ordering::Relaxed), native)
}

const SHORT_TEXT: usize = 512;
const BUCKETS: usize = 128;

fn bucket(key: impl Hash, count: usize) -> usize {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish() as usize % count
}

struct Measurement {
    text: Box<str>,
    face: Face,
    context: Context,
    size: (i32, i32),
}

// Four entries per bucket keep adjacent labels from continually evicting one
// another. Verify the entire key and release the borrow before native calls.
fn cached_size(
    text: &str,
    style: Style,
    context: Context,
    measure: impl FnOnce() -> (i32, i32),
) -> (i32, i32) {
    thread_local! {
        static SIZES: RefCell<Vec<[Option<Measurement>; 4]>> =
            RefCell::new((0..BUCKETS).map(|_| Default::default()).collect());
    }
    if text.len() > SHORT_TEXT {
        return measure();
    }
    let face = face(style);
    let slot = bucket((text, face), BUCKETS);
    if let Some(size) = SIZES.with_borrow_mut(|sizes| {
        let entries = &mut sizes[slot];
        for i in 0..entries.len() {
            let m = entries[i].as_ref()?;
            if m.context == context && m.face == face && m.text.as_ref() == text {
                let size = m.size;
                if i != 0 {
                    entries[..=i].rotate_right(1);
                }
                return Some(size);
            }
        }
        None
    }) {
        return size;
    }
    let size = measure();
    if size.1 > 0 {
        SIZES.with_borrow_mut(|sizes| {
            let entries = &mut sizes[slot];
            entries.rotate_right(1);
            entries[0] = Some(Measurement {
                text: text.into(),
                face,
                context,
                size,
            });
        });
    }
    size
}

/// The logical width and height a text item needs to show `text` in this style
/// without truncation. Explicit newlines start new lines.
pub fn measure(text: &str, style: Style) -> (i32, i32) {
    measure_in(text, style, context())
}

fn measure_in(text: &str, style: Style, context: Context) -> (i32, i32) {
    let text = if text.contains('\0') {
        Cow::Owned(text.replace('\0', ""))
    } else {
        Cow::Borrowed(text)
    };
    #[cfg(windows)]
    let text = drawable(&text);
    cached_size(&text, style, context, || os::measure(&text, style))
}

/// The width of a label, for lists that grow to their longest one.
pub(crate) fn label_width(text: &str, style: Style) -> i32 {
    measure(text, style).0
}

/// Add newlines so that no line is wider than `width` in this style, following
/// [`onbit_core::text::wrap`].
pub fn wrap(text: &str, style: Style, width: i32) -> String {
    let context = context();
    cached_wrap(text, style, width, context, |line| {
        measure_in(line, style, context)
    })
}

struct Wrapped {
    text: Box<str>,
    face: Face,
    width: i32,
    context: Context,
    lines: String,
}

// Repeated layout of a short paragraph should not have to rediscover each
// line break. Do not retain a wrap based on a failed native measurement.
fn cached_wrap(
    text: &str,
    style: Style,
    width: i32,
    context: Context,
    mut measure: impl FnMut(&str) -> (i32, i32),
) -> String {
    const SLOTS: usize = 16;
    thread_local! {
        static WRAPS: RefCell<[Option<Wrapped>; SLOTS]> = const { RefCell::new([const { None }; SLOTS]) };
    }
    let face = face(style);
    let slot = (text.len() <= SHORT_TEXT).then(|| bucket((text, face, width), SLOTS));
    if let Some(slot) = slot
        && let Some(lines) = WRAPS.with_borrow(|wraps| {
            let w = wraps[slot].as_ref()?;
            (w.context == context && w.width == width && w.face == face && w.text.as_ref() == text)
                .then(|| w.lines.clone())
        })
    {
        return lines;
    }
    let mut valid = true;
    let lines = text::wrap(text, f64::from(width), |line| {
        let (w, h) = measure(line);
        valid &= h > 0;
        f64::from(w)
    })
    .join("\n");
    if valid && let Some(slot) = slot {
        WRAPS.with_borrow_mut(|wraps| {
            wraps[slot] = Some(Wrapped {
                text: text.into(),
                face,
                width,
                context,
                lines: lines.clone(),
            });
        });
    }
    lines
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
    face(a) == face(b)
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
    fn sizes_distinguish_face_text_scale_and_font_registration() {
        let s = Style::Custom(Font::new(14.5));
        let t = "Measure 한글 🎉";
        assert_eq!(cached_size(t, s, (1, 100), || (46, 24)), (46, 24));
        assert_eq!(
            cached_size(t, s, (1, 100), || panic!("measured twice")),
            (46, 24)
        );
        assert_eq!(cached_size(t, s, (1, 150), || (49, 26)), (49, 26));
        assert_eq!(cached_size(t, s, (2, 150), || (50, 27)), (50, 27));
        assert_eq!(cached_size(t, Style::Body, (2, 150), || (42, 19)), (42, 19));
        assert_eq!(cached_size("Other", s, (2, 150), || (20, 22)), (20, 22));
        assert_eq!(cached_size("retry", s, (2, 150), || (0, 0)), (0, 0));
        assert_eq!(cached_size("retry", s, (2, 150), || (19, 22)), (19, 22));
    }

    #[test]
    fn colors_reuse_metrics_but_faces_stay_distinct() {
        let f = Font::new(14.4);
        let key = (77, 150);
        for (i, s) in [
            Style::Body,
            Style::Title,
            Style::Custom(f),
            Style::Custom(Font::new(14.49)),
            Style::Custom(f.weight(Weight::MEDIUM)),
            Style::Custom(f.monospace()),
            Style::Custom(f.family("Other")),
        ]
        .into_iter()
        .enumerate()
        {
            let size = (100 + i as i32, 28);
            assert_eq!(cached_size("온빛", s, key, || size), size);
            assert_eq!(
                cached_size("온빛", s.colored(0xab12cd), key, || panic!(
                    "measured again"
                )),
                size
            );
        }
    }

    #[test]
    fn colliding_labels_stay_separate_and_evict_the_least_recently_used() {
        let s = Style::Heading;
        let key = (94, 100);
        let labels: Vec<_> = (0..=4 * BUCKETS).map(|i| format!("Label {i}")).collect();
        let mut buckets = vec![Vec::new(); BUCKETS];
        for label in &labels {
            buckets[bucket((label.as_str(), face(s)), BUCKETS)].push(label.as_str());
        }
        let labels = buckets.iter().find(|v| v.len() >= 5).unwrap();
        for (i, label) in labels[..4].iter().enumerate() {
            cached_size(label, s, key, || (i as i32, 20));
        }
        assert_eq!(cached_size(labels[0], s, key, || unreachable!()), (0, 20));
        cached_size(labels[4], s, key, || (4, 20));
        for i in [0, 2, 3, 4] {
            assert_eq!(
                cached_size(labels[i], s, key, || unreachable!()),
                (i as i32, 20)
            );
        }
        assert_eq!(cached_size(labels[1], s, key, || (10, 20)), (10, 20));
    }

    #[test]
    fn wraps_use_face_width_and_context_and_retry_failures() {
        let t = "a b";
        let s = Style::Body;
        let c = (90, 100);
        let small = |line: &str| (line.len() as i32, 18);
        let large = |line: &str| (line.len() as i32 * 2, 22);
        assert_eq!(cached_wrap(t, s, 3, c, small), t);
        assert_eq!(
            cached_wrap(t, s.colored(0x123456), 3, c, |_| unreachable!()),
            t
        );
        assert_eq!(cached_wrap(t, s, 2, c, small), "a\nb");
        assert_eq!(cached_wrap(t, Style::Title, 3, c, large), "a\nb");
        assert_eq!(cached_wrap(t, s, 3, (90, 200), large), "a\nb");
        assert_eq!(cached_wrap(t, s, 3, (91, 200), small), t);
        assert_eq!(cached_wrap("c d", s, 2, c, |_| (0, 0)), "c d");
        assert_eq!(cached_wrap("c d", s, 2, c, small), "c\nd");
    }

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
