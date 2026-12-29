//! Keep the glyphs and spacing Core Text measured for a changing number.
//! A digit's advance depends on the following digit. Learn those pairs
//! from complete lines and fall back to shaping on every unknown pair.
//! Only plain, left-aligned labels backed by a single system-font run
//! qualify. The native control still owns the string and accessibility.
use super::*;
use std::cell::RefCell;
#[repr(C)]
#[derive(Clone, Copy)]
struct CFRange {
    location: isize,
    length: isize,
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTLineGetGlyphRuns(line: Id) -> Id;
    fn CTRunGetStatus(run: Id) -> u32;
    fn CTRunGetAttributes(run: Id) -> Id;
    fn CTFontDrawGlyphs(
        font: Id,
        glyphs: *const u16,
        points: *const NSPoint,
        len: usize,
        context: Id,
    );
    fn CTRunGetGlyphCount(run: Id) -> isize;
    fn CTRunGetGlyphs(run: Id, range: CFRange, output: *mut u16);
    fn CTRunGetAdvances(run: Id, range: CFRange, output: *mut NSSize);
    fn CTRunGetPositions(run: Id, range: CFRange, output: *mut NSPoint);
}

unsafe extern "C" {
    fn CGContextSetFillColorWithColor(context: Id, color: Id);
    fn CGContextTranslateCTM(context: Id, x: f64, y: f64);
}

const MAX: usize = 64;
const LIMIT: usize = 8;
const END: usize = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Glyph {
    id: u16,
    advance: f64,
}

type Parts<'a> = (&'a [u16], &'a [u16], &'a [u16]);

// Keep ligatures, punctuation, fractional numbers, scripts with shaping,
// and digits attached to words on the complete Core Text path.
fn split(text: &[u16]) -> Option<Parts<'_>> {
    let digit = |ch: &u16| (u16::from(b'0')..=u16::from(b'9')).contains(ch);
    if text.len() > MAX
        || !text
            .iter()
            .all(|ch| matches!(ch, 32 | 48..=57 | 65..=90 | 97..=122))
    {
        return None;
    }
    let start = text.iter().position(digit)?;
    let end = text.iter().rposition(digit)? + 1;
    let (before, number, after) = (&text[..start], &text[start..end], &text[end..]);
    if before.last().is_some_and(|&c| c != u16::from(b' '))
        || after.first().is_some_and(|&c| c != u16::from(b' '))
        || !number.iter().all(digit)
    {
        return None;
    }
    Some((before, number, after))
}

fn pairs(number: &[u16]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let index = |&unit: &u16| usize::from(unit - u16::from(b'0'));
    number
        .iter()
        .map(index)
        .zip(number.iter().skip(1).map(index).chain([END]))
}

// A template owns a fixed amount of digit data even when a list has
// millions of rows. An inconsistent run retires its fast path.
struct Pattern {
    before: Vec<u16>,
    after: Vec<u16>,
    face: Retained<Obj>,
    ink: Retained<Obj>,
    // Row labels have fixed sRGB colors. A change of ink selects a
    // different pattern, including when the theme changes.
    cg_ink: Retained<Obj>,
    prefix: Vec<Glyph>,
    suffix: Vec<Glyph>,
    height: f64,
    digits: [[Option<Glyph>; END + 1]; END],
    disabled: bool,
}

thread_local! {
    static CACHE: RefCell<Vec<Pattern>> = const { RefCell::new(Vec::new()) };
}

struct Layout {
    glyphs: [u16; MAX],
    positions: [NSPoint; MAX],
    len: usize,
    width: f64,
}

impl Layout {
    fn push(&mut self, g: Glyph) {
        self.glyphs[self.len] = g.id;
        self.positions[self.len].x = self.width;
        self.len += 1;
        self.width += g.advance;
    }
}

impl Pattern {
    fn matches(&self, label: &Label<'_>) -> bool {
        Retained::as_ptr(&self.face) == label.face
            && Retained::as_ptr(&self.ink) == label.ink
            && self.before == label.parts.0
            && self.after == label.parts.2
    }
    fn layout(&self, number: &[u16], size: NSSize) -> Option<Layout> {
        if self.disabled || self.height > size.height {
            return None;
        }
        let mut layout = Layout {
            glyphs: [0; MAX],
            positions: [NSPoint::new(0., 0.); MAX],
            len: 0,
            width: 0.,
        };
        for &glyph in &self.prefix {
            layout.push(glyph)
        }
        for (digit, next) in pairs(number) {
            layout.push(self.digits[digit][next]?)
        }
        for &glyph in &self.suffix {
            layout.push(glyph)
        }
        (layout.width <= size.width).then_some(layout)
    }
    fn learn(&mut self, number: &[u16], run: &[Glyph], height: f64) {
        let (prefix, tail) = run.split_at(self.before.len());
        let (numerals, suffix) = tail.split_at(number.len());
        if self.prefix != prefix || self.suffix != suffix || self.height != height {
            self.disabled = true;
            return;
        }
        for ((digit, next), &glyph) in pairs(number).zip(numerals) {
            if self.digits[digit][next]
                .replace(glyph)
                .is_some_and(|old| old != glyph)
            {
                self.disabled = true;
                break;
            }
        }
    }
}

// Copy only a one-to-one left-to-right run with no positioning offsets.
// The single run's length must fit each of the three output buffers.
unsafe fn measured(line: Id, face: Id, len: usize) -> Option<Vec<Glyph>> {
    let runs = CTLineGetGlyphRuns(line);
    let count: usize = msg_send![runs, count];
    if count != 1 || len > MAX {
        return None;
    }
    let run: Id = msg_send![runs,objectAtIndex:0usize];
    if CTRunGetStatus(run) != 0 || CTRunGetGlyphCount(run) != len as isize {
        return None;
    }
    let attrs = CTRunGetAttributes(run);
    let actual: Id = msg_send![attrs,objectForKey:NSFontAttributeName];
    if actual != face {
        return None;
    }
    let mut glyphs = [0u16; MAX];
    let mut advances = [NSSize::new(0., 0.); MAX];
    let mut positions = [NSPoint::new(0., 0.); MAX];
    let range = CFRange {
        location: 0,
        length: len as isize,
    };
    CTRunGetGlyphs(run, range, glyphs.as_mut_ptr());
    CTRunGetAdvances(run, range, advances.as_mut_ptr());
    CTRunGetPositions(run, range, positions.as_mut_ptr());
    let mut x = 0.;
    let mut values = Vec::with_capacity(len);
    for i in 0..len {
        if positions[i].x != x || positions[i].y != 0. || advances[i].height != 0. || glyphs[i] == 0
        {
            return None;
        }
        x += advances[i].width;
        values.push(Glyph {
            id: glyphs[i],
            advance: advances[i].width,
        });
    }
    (metrics(line).0 == x).then_some(values)
}

pub(in crate::mac) struct Label<'a> {
    parts: Parts<'a>,
    face: Id,
    ink: Id,
}

impl<'a> Label<'a> {
    pub(in crate::mac) unsafe fn new(text: &'a [u16], attrs: Id, face: Id) -> Option<Self> {
        let parts = split(text)?;
        let ink: Id = msg_send![attrs,objectForKey:NSForegroundColorAttributeName];
        if ink.is_null() || !msg_send![ink,isKindOfClass:class!(NSColor)] {
            return None;
        }
        Some(Self { parts, face, ink })
    }

    pub(super) unsafe fn learn(&self, line: Id) {
        let (before, number, after) = self.parts;
        let len = before.len() + number.len() + after.len();
        let Some(values) = measured(line, self.face, len) else {
            return;
        };
        let (_, ascent, descent) = metrics(line);
        let height = ascent + descent;
        CACHE.with_borrow_mut(|patterns| {
            if let Some(p) = patterns.iter_mut().rev().find(|p| p.matches(self)) {
                p.learn(number, &values, height);
                return;
            }
            let cg: *const std::ffi::c_void = msg_send![self.ink, CGColor];
            let Some(cg_ink) = Retained::retain(cg.cast_mut().cast()) else {
                return;
            };
            if patterns.len() == LIMIT {
                patterns.remove(0);
            }
            let mut pattern = Pattern {
                before: before.into(),
                after: after.into(),
                face: Retained::retain(self.face).unwrap(),
                ink: Retained::retain(self.ink).unwrap(),
                cg_ink,
                prefix: values[..before.len()].to_vec(),
                suffix: values[values.len() - after.len()..].to_vec(),
                height,
                digits: [[None; END + 1]; END],
                disabled: false,
            };
            pattern.learn(number, &values, height);
            patterns.push(pattern);
        });
    }

    pub(in crate::mac) unsafe fn draw(
        &self,
        rect: NSRect,
        ascent: f64,
        context: Option<Id>,
    ) -> bool {
        let layout = CACHE.with_borrow(|patterns| {
            patterns
                .iter()
                .rev()
                .find(|p| p.matches(self))
                .and_then(|pattern| {
                    pattern
                        .layout(self.parts.1, rect.size)
                        .map(|line| (line, pattern.cg_ink.clone()))
                })
        });
        let Some((layout, cg_ink)) = layout else {
            return false;
        };
        #[cfg(test)]
        USED.set(USED.get() + 1);
        #[cfg(feature = "diagnostics")]
        let _draw = list_measure::span("caption_digits");
        // CTFontDrawGlyphs uses user coordinates. Match draw_row's flipped baseline.
        let cg = context.unwrap_or_else(|| {
            let ns: Id = msg_send![class!(NSGraphicsContext), currentContext];
            msg_send![ns, CGContext]
        });
        let matrix = CGContextGetTextMatrix(cg);
        CGContextSaveGState(cg);
        if context.is_some() {
            CGContextSetFillColorWithColor(cg, Retained::as_ptr(&cg_ink).cast_mut());
        } else {
            let _: () = msg_send![self.ink, setFill];
        }
        CGContextTranslateCTM(cg, rect.origin.x, rect.origin.y + ascent.round());
        CGContextScaleCTM(cg, 1., -1.);
        CGContextSetTextMatrix(cg, Matrix([1., 0., 0., 1., 0., 0.]));
        CTFontDrawGlyphs(
            self.face,
            layout.glyphs.as_ptr(),
            layout.positions.as_ptr(),
            layout.len,
            cg,
        );
        CGContextRestoreGState(cg);
        CGContextSetTextMatrix(cg, matrix);
        true
    }
}

#[cfg(test)]
thread_local! {
    pub(in crate::mac) static USED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_isolated_decimal_runs_can_use_a_template() {
        let utf16 = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        for s in [
            "",
            "alpha",
            "B12",
            "12pt",
            "١۲",
            "Alpha 1/2",
            "Line 1\n",
            "1 2",
            "3.4",
            "문서 88",
            "🖼 1",
        ] {
            assert!(split(&utf16(s)).is_none(), "{s}");
        }
        assert!(split(&utf16(&"9".repeat(MAX + 1))).is_none());
        let text = utf16("Room 712 guests");
        let (left, n, right) = split(&text).unwrap();
        assert_eq!(left, utf16("Room "));
        assert_eq!(right, utf16(" guests"));
        assert_eq!(pairs(n).collect::<Vec<_>>(), [(7, 1), (1, 2), (2, END)]);
    }

    #[test]
    fn only_known_spacing_fits_and_inconsistent_runs_stop_replay() {
        autoreleasepool(|_| unsafe {
            let ink = color(0xabcdef);
            let cg: *const std::ffi::c_void = msg_send![ink, CGColor];
            let mut p = Pattern {
                before: vec![],
                after: vec![],
                face: Retained::retain(font(Style::Body)).unwrap(),
                ink: Retained::retain(ink).unwrap(),
                cg_ink: Retained::retain(cg.cast_mut().cast()).unwrap(),
                prefix: vec![],
                suffix: vec![],
                height: 16.,
                digits: [[None; END + 1]; END],
                disabled: false,
            };
            let one = Glyph { id: 1, advance: 6. };
            let seven = Glyph { id: 7, advance: 8. };
            let tight = Glyph {
                id: 7,
                advance: 7.5,
            };
            let size = NSSize::new(22., 16.);
            p.learn(&[55, 49], &[tight, one], 16.);
            p.learn(&[49, 55], &[one, seven], 16.);
            let repeated = [55, 49, 55];
            let line = p.layout(&repeated, size).unwrap();
            assert_eq!(&line.glyphs[..line.len], &[7, 1, 7]);
            assert_eq!(line.positions[2].x, 13.5);
            assert_eq!(line.width, 21.5);
            assert!(p.layout(&[55, 55], size).is_none());
            assert!(p.layout(&repeated, NSSize::new(21., 16.)).is_none());
            assert!(p.layout(&repeated, NSSize::new(22., 15.)).is_none());
            p.learn(&[55, 49], &[seven, one], 16.);
            assert!(p.layout(&repeated, size).is_none());
        });
    }
}
