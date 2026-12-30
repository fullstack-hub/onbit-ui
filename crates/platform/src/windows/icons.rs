use super::*;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Face {
    Fluent,
    Mdl2,
}

impl Face {
    fn name(self) -> &'static str {
        match self {
            Self::Fluent => "Segoe Fluent Icons",
            Self::Mdl2 => "Segoe MDL2 Assets",
        }
    }

    fn name_w(self) -> *const u16 {
        match self {
            Self::Fluent => w!("Segoe Fluent Icons"),
            Self::Mdl2 => w!("Segoe MDL2 Assets"),
        }
    }
}

// Unicode private-use codepoints from the Microsoft iconography tables. Keep
// separate columns because some names have different equivalents on Windows 10.
// https://learn.microsoft.com/windows/apps/design/iconography/segoe-fluent-icons-font
// https://learn.microsoft.com/windows/apps/design/iconography/segoe-ui-symbol-font
fn glyphs(icon: Option<Icon>) -> (u16, u16) {
    match icon {
        Some(Icon::Download) => (0xe896, 0xe896),     // Download
        Some(Icon::Swap) => (0xe8ab, 0xe8ab),         // Switch
        Some(Icon::Refresh) => (0xe72c, 0xe72c),      // Refresh
        Some(Icon::Up) => (0xe74a, 0xe74a),           // Up
        Some(Icon::Sort) => (0xe8cb, 0xe8cb),         // Sort
        Some(Icon::OpenExternal) => (0xe8a7, 0xe8a7), // OpenInNewWindow
        Some(Icon::Bolt) => (0xe945, 0xe945),         // LightningBolt
        Some(Icon::Calculator) => (0xe8ef, 0xe8ef),   // Calculator
        Some(Icon::PieChart) => (0xe9d2, 0xe9d2),     // Drawn as a vector below
        Some(Icon::CheckCircle) => (0xe930, 0xe930),  // Completed
        Some(Icon::CheckCircleFilled) => (0xec61, 0xec61), // CompletedSolid
        Some(Icon::ChevronLeft) => (0xe76b, 0xe76b),  // ChevronLeft
        Some(Icon::ChevronRight) => (0xe76c, 0xe76c), // ChevronRight
        Some(Icon::ChevronDown) => (0xe70d, 0xe70d),
        Some(Icon::ChevronUp) => (0xe70e, 0xe70e),
        Some(Icon::Checkmark) => (0xe73e, 0xe73e),
        Some(Icon::CircleFilled) => (0xea3b, 0xea3b), // CircleFill
        Some(Icon::Clock) => (0xe917, 0xec92),        // Clock / DateTime
        Some(Icon::History) => (0xe81c, 0xe81c),      // History
        Some(Icon::Cloud) => (0xe753, 0xe753),        // Cloud
        Some(Icon::CreditCard) => (0xe8c7, 0xe8c7),   // PaymentCard
        Some(Icon::Cursor) => (0xe7c9, 0xe7c9),       // TouchPointer
        Some(Icon::DesktopComputer) => (0xe7fb, 0xe7fb), // DeviceMonitorNoPic
        Some(Icon::Display) => (0xe7f4, 0xe7f4),      // TVMonitor
        Some(Icon::Document) => (0xe8a5, 0xe8a5),     // Document
        Some(Icon::Copy) => (0xe8c8, 0xe8c8),         // Copy
        Some(Icon::RichDocument) => (0xe9f9, 0xe9f9), // ReportDocument
        Some(Icon::TextDocument) => (0xe7c3, 0xe7c3), // Page
        Some(Icon::Archive) => (0xf012, 0xe7b8),      // ZipFolder / Package
        Some(Icon::More) => (0xe712, 0xe712),         // More
        Some(Icon::ExternalDrive) => (0xeda2, 0xeda2), // HardDrive
        Some(Icon::Eye) => (0xe890, 0xe890),          // View
        Some(Icon::Film) => (0xe714, 0xe714),         // Video
        Some(Icon::Folder) => (0xe8b7, 0xe8b7),       // Folder
        Some(Icon::FolderRemove) => (0xe8b7, 0xe8b7), // Folder, with remove badge
        Some(Icon::FolderFilled) => (0xe8d5, 0xe8d5), // FolderFill
        Some(Icon::GameController) => (0xe7fc, 0xe7fc), // Game
        Some(Icon::Settings) => (0xe713, 0xe713),     // Settings / Setting
        Some(Icon::Globe) => (0xe774, 0xe774),        // Globe
        Some(Icon::Home) => (0xe80f, 0xe80f),         // Home
        Some(Icon::RemoteFolder) => (0xe8b7, 0xe8b7), // Folder with cloud badge
        Some(Icon::CloudDownload) => (0xe753, 0xe753), // Cloud, with download badge
        Some(Icon::Info) => (0xe946, 0xe946),         // Info
        Some(Icon::InternalDrive) => (0xeda2, 0xeda2), // HardDrive
        Some(Icon::Key) => (0xe8d7, 0xe8d7),          // Permissions
        Some(Icon::Keyboard) => (0xe765, 0xe765),     // KeyboardClassic
        Some(Icon::Laptop) => (0xe7f8, 0xe7f8),       // DeviceLaptopNoPic
        Some(Icon::Link) => (0xe71b, 0xe71b),         // Link
        Some(Icon::LockShield) => (0xea18, 0xea18),   // Shield, with lock badge
        Some(Icon::MiniComputer) => (0xe772, 0xe772), // Devices
        Some(Icon::Search) => (0xe721, 0xe721),       // Search
        Some(Icon::Network) => (0xe968, 0xe968),      // Network
        Some(Icon::Edit) => (0xe70f, 0xe70f),         // Edit
        Some(Icon::People) => (0xe716, 0xe716),       // People
        Some(Icon::VerifiedPerson) => (0xe77b, 0xe77b), // Contact, with shield badge
        Some(Icon::Person) => (0xe77b, 0xe77b),       // Contact
        Some(Icon::PersonFilled) => (0xea8c, 0xea8c), // ContactSolid
        Some(Icon::Photo) => (0xe91b, 0xe91b),        // Photo
        Some(Icon::PhotoCollection) => (0xe7aa, 0xe7c5), // PhotoCollection / BrowsePhotos
        Some(Icon::Play) => (0xe768, 0xe768),         // Play
        Some(Icon::Plus) => (0xe710, 0xe710),         // Add
        Some(Icon::SplitView) => (0xf740, 0xf740),    // Split20
        Some(Icon::Server) => (0xe969, 0xe969),       // StorageNetworkWireless
        Some(Icon::Sidebar) => (0xe8a0, 0xe8a0),      // OpenPane
        Some(Icon::Sparkles) => (0xf1ba, 0xe734),     // SquareSparkle / FavoriteStar
        Some(Icon::Grid) => (0xf0e2, 0xf0e2),         // GridView
        Some(Icon::Stack) => (0xe7c4, 0xe7c4),        // TaskView
        Some(Icon::Star) => (0xe734, 0xe734),
        Some(Icon::StarFilled) => (0xe735, 0xe735), // FavoriteStar
        Some(Icon::Table) => (0xe8a9, 0xe8a9),      // ViewAll
        Some(Icon::Terminal) => (0xe756, 0xe756),   // CommandPrompt
        Some(Icon::TerminalFilled) => (0xe756, 0xe756), // CommandPrompt
        Some(Icon::FindInDocument) => (0xe8a5, 0xe8a5), // Document, with search badge
        Some(Icon::Trash) => (0xe74d, 0xe74d),      // Delete
        Some(Icon::Tray) => (0xe8e5, 0xe8e5),       // OpenFile
        Some(Icon::Waveform) => (0xebc5, 0xebc5),   // VolumeBars
        Some(Icon::Activity) => (0xe9d9, 0xe9d9),   // Diagnostic
        Some(Icon::Close) => (0xe8bb, 0xe8bb),      // ChromeClose
        _ => (0xf142, 0xf142),                      // StatusCircleQuestionMark
    }
}

type FontGlyph = (Face, u16);

#[derive(Default)]
pub(super) struct NativeIcons {
    fonts: RefCell<HashMap<(Face, i32), HFONT>>,
    resolved: RefCell<HashMap<Option<Icon>, Option<FontGlyph>>>,
    extents: RefCell<HashMap<(HFONT, u16), (i32, i32)>>,
}

impl NativeIcons {
    unsafe fn font(&self, face: Face, size: i32) -> HFONT {
        *self
            .fonts
            .borrow_mut()
            .entry((face, size))
            .or_insert_with(|| {
                CreateFontW(
                    -size,
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    0,
                    0,
                    5,
                    0,
                    face.name_w(),
                )
            })
    }

    unsafe fn probe(&self, dc: HDC, face: Face, codepoint: u16) -> bool {
        let font = self.font(face, 16);
        if font.is_null() {
            return false;
        }
        let old = SelectObject(dc, font);
        let mut actual = [0; 64];
        let got = GetTextFaceW(dc, actual.len() as i32, actual.as_mut_ptr());
        let len = actual.iter().position(|c| *c == 0).unwrap_or(actual.len());
        let correct_face =
            got > 0 && String::from_utf16_lossy(&actual[..len]).eq_ignore_ascii_case(face.name());
        let mut index = 0;
        let has_glyph = correct_face
            && GetGlyphIndicesW(dc, &codepoint, 1, &mut index, GGI_MARK_NONEXISTING_GLYPHS) == 1
            && index != u16::MAX;
        SelectObject(dc, old);
        has_glyph
    }

    unsafe fn resolve(&self, dc: HDC, icon: Option<Icon>) -> Option<FontGlyph> {
        *self.resolved.borrow_mut().entry(icon).or_insert_with(|| {
            let (fluent, mdl2) = glyphs(icon);
            [(Face::Fluent, fluent), (Face::Mdl2, mdl2)]
                .into_iter()
                .find(|&(face, codepoint)| self.probe(dc, face, codepoint))
        })
    }

    /// One native symbol has no line wrapping or mnemonic interpretation.
    /// Keep its GDI extent with the window's fixed-size fonts. Colors,
    /// locations and row IDs never enter this cache.
    unsafe fn draw_symbol(&self, dc: HDC, font: HFONT, codepoint: u16, rect: RECT) -> bool {
        const MAX_EXTENTS: usize = 256;
        let mut extents = self.extents.borrow_mut();
        let (w, h) = match extents.get(&(font, codepoint)).copied() {
            Some(size) => size,
            None => {
                let mut size = SIZE::default();
                if GetTextExtentPoint32W(dc, &codepoint, 1, &mut size) == 0
                    || size.cx <= 0
                    || size.cy <= 0
                {
                    return false;
                }
                if extents.len() >= MAX_EXTENTS {
                    extents.clear();
                }
                extents.insert((font, codepoint), (size.cx, size.cy));
                (size.cx, size.cy)
            }
        };
        let (x, y) = (rect.right - rect.left - w, rect.bottom - rect.top - h);
        if x < 0 || y < 0 {
            return false;
        }
        ExtTextOutW(
            dc,
            rect.left + x / 2,
            rect.top + y / 2,
            ETO_CLIPPED,
            &rect,
            &codepoint,
            1,
            null(),
        ) != 0
    }

    unsafe fn symbol(&self, dc: HDC, font: HFONT, codepoint: u16, mut rect: RECT) {
        let old = SelectObject(dc, font);
        if old.is_null() || !self.draw_symbol(dc, font, codepoint, rect) {
            DrawTextW(
                dc,
                &codepoint,
                1,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
        SelectObject(dc, old);
    }

    pub(super) unsafe fn draw(&self, dc: HDC, name: &str, style: Style, rect: RECT) {
        let side = (rect.right - rect.left).min(rect.bottom - rect.top).max(1);
        let icon_name = Icon::from_name(name);
        if let Some(icon) = icon_name
            && draw_geometry(dc, icon, style, rect, side)
        {
            return;
        }
        if icon_name == Some(Icon::TerminalFilled) {
            let x = rect.left + (rect.right - rect.left - side) / 2;
            let y = rect.top + (rect.bottom - rect.top - side) / 2;
            let px = |n| (n * side + 8) / 16;
            // Subtract the prompt from the filled window so it remains
            // transparent on either a light or dark background.
            let body = CreateRectRgn(x + px(1), y + px(3), x + side - px(1), y + side - px(3));
            let mut points = [
                POINT {
                    x: x + px(4),
                    y: y + px(6),
                },
                POINT {
                    x: x + px(7),
                    y: y + px(8),
                },
                POINT {
                    x: x + px(4),
                    y: y + px(10),
                },
                POINT {
                    x: x + px(4),
                    y: y + px(9),
                },
                POINT {
                    x: x + px(6),
                    y: y + px(8),
                },
                POINT {
                    x: x + px(4),
                    y: y + px(7),
                },
            ];
            let prompt = CreatePolygonRgn(points.as_mut_ptr(), points.len() as i32, ALTERNATE);
            let cursor = CreateRectRgn(x + px(8), y + px(9), x + px(12), y + px(10));
            let brush = CreateSolidBrush(rgb(style.rgb()));
            let drawn =
                !body.is_null() && !prompt.is_null() && !cursor.is_null() && !brush.is_null();
            if drawn {
                CombineRgn(body, body, prompt, RGN_DIFF);
                CombineRgn(body, body, cursor, RGN_DIFF);
                FillRgn(dc, body, brush);
            }
            if !body.is_null() {
                DeleteObject(body);
            }
            if !prompt.is_null() {
                DeleteObject(prompt);
            }
            if !cursor.is_null() {
                DeleteObject(cursor);
            }
            if !brush.is_null() {
                DeleteObject(brush);
            }
            if drawn {
                return;
            }
        }
        if icon_name == Some(Icon::PieChart) {
            let x = rect.left + (rect.right - rect.left - side) / 2;
            let y = rect.top + (rect.bottom - rect.top - side) / 2;
            let inset = (side / 8).max(1);
            let center_x = x + side / 2;
            let center_y = y + side / 2;
            let pen = CreatePen(PS_SOLID, (side / 14).max(1), rgb(style.rgb()));
            if !pen.is_null() {
                let old_pen = SelectObject(dc, pen);
                let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
                Ellipse(dc, x + inset, y + inset, x + side - inset, y + side - inset);
                MoveToEx(dc, center_x, y + inset, null_mut());
                LineTo(dc, center_x, center_y);
                LineTo(dc, x + side - inset, center_y);
                SelectObject(dc, old_brush);
                SelectObject(dc, old_pen);
                DeleteObject(pen);
                return;
            }
        }
        if let Some((face, codepoint)) = self.resolve(dc, icon_name) {
            // These meanings require a badge; neither Windows icon font
            // provides the combined symbol on all supported versions.
            let badge = match icon_name {
                Some(Icon::RemoteFolder) => Some(0xe753),
                Some(Icon::CloudDownload) => Some(0xe896), // Download
                Some(Icon::LockShield) => Some(0xe72e),    // Lock
                Some(Icon::FolderRemove) => Some(0xe738),  // Remove
                Some(Icon::VerifiedPerson) => Some(0xea18), // Shield
                Some(Icon::FindInDocument) => Some(0xe721), // Search
                Some(Icon::ExternalDrive) => Some(0xe8ce), // MapDrive
                _ => None,
            };
            let mut main = rect;
            let width = if badge.is_some() {
                main.right -= side / 3;
                main.bottom -= side / 3;
                side * 3 / 5
            } else {
                side * 3 / 4
            };
            let font = self.font(face, width.max(1));
            if !font.is_null() {
                SetTextColor(dc, rgb(style.rgb()));
                self.symbol(dc, font, codepoint, main);
                if let Some(codepoint) = badge {
                    let badge_font = self.font(face, (side * 2 / 5).max(1));
                    if !badge_font.is_null() && self.probe(dc, face, codepoint) {
                        let badge_rect = RECT {
                            left: rect.left + side * 3 / 5,
                            top: rect.top + side * 3 / 5,
                            right: rect.left + side,
                            bottom: rect.top + side,
                        };
                        self.symbol(dc, badge_font, codepoint, badge_rect);
                    }
                }
                return;
            }
        }

        // Shared stock HICONs belong to Windows and must not be destroyed.
        let icon = LoadIconW(null_mut(), IDI_INFORMATION);
        if !icon.is_null() {
            DrawIconEx(
                dc,
                rect.left + (rect.right - rect.left - side) / 2,
                rect.top + (rect.bottom - rect.top - side) / 2,
                icon,
                side,
                side,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }

    #[cfg(feature = "diagnostics")]
    pub(super) unsafe fn missing(&self, hwnd: HWND) -> Vec<Icon> {
        let dc = GetDC(hwnd);
        let missing = Icon::ALL
            .iter()
            .copied()
            .filter(|&icon| dc.is_null() || self.resolve(dc, Some(icon)).is_none())
            .collect();
        if !dc.is_null() {
            ReleaseDC(hwnd, dc);
        }
        missing
    }
}

// The Segoe glyphs for Split20 and ViewAll depict a split keyboard and
// a grid. Use the same GDI coordinate system as the rest of the control.
unsafe fn draw_geometry(dc: HDC, icon: Icon, style: Style, rect: RECT, side: i32) -> bool {
    let paths: &[&[(i32, i32)]] = match icon {
        Icon::SplitView => &[
            &[(2, 4), (22, 4), (22, 20), (2, 20), (2, 4)],
            &[(12, 4), (12, 20)],
        ],
        Icon::Table => &[
            &[(2, 4), (22, 4), (22, 20), (2, 20), (2, 4)],
            &[(2, 9), (22, 9)],
            &[(2, 14), (22, 14)],
            &[(9, 4), (9, 20)],
            &[(15, 4), (15, 20)],
        ],
        Icon::TextDocument => &[
            &[(5, 2), (14, 2), (19, 7), (19, 22), (5, 22), (5, 2)],
            &[(14, 2), (14, 7), (19, 7)],
            &[(8, 11), (16, 11)],
            &[(8, 14), (16, 14)],
            &[(8, 17), (14, 17)],
        ],
        Icon::Tray => &[&[
            (2, 13),
            (6, 5),
            (18, 5),
            (22, 13),
            (22, 19),
            (2, 19),
            (2, 13),
            (8, 13),
            (10, 16),
            (14, 16),
            (16, 13),
            (22, 13),
        ]],
        Icon::Waveform => &[
            &[(3, 10), (3, 14)],
            &[(6, 6), (6, 18)],
            &[(9, 9), (9, 15)],
            &[(12, 3), (12, 21)],
            &[(15, 6), (15, 18)],
            &[(18, 8), (18, 16)],
            &[(21, 10), (21, 14)],
        ],
        Icon::DesktopComputer => &[
            &[(2, 5), (15, 5), (15, 16), (2, 16), (2, 5)],
            &[(9, 16), (9, 20)],
            &[(5, 20), (13, 20)],
            &[(18, 4), (22, 4), (22, 20), (18, 20), (18, 4)],
            &[(19, 7), (21, 7)],
        ],
        Icon::MiniComputer => &[
            &[(3, 8), (21, 8), (21, 16), (3, 16), (3, 8)],
            &[(6, 19), (18, 19)],
            &[(16, 12), (18, 12)],
        ],
        Icon::Server => &[
            &[(3, 4), (21, 4), (21, 20), (3, 20), (3, 4)],
            &[(3, 12), (21, 12)],
            &[(6, 8), (9, 8)],
            &[(6, 16), (9, 16)],
        ],
        Icon::Cursor => &[&[
            (5, 2),
            (19, 13),
            (13, 13),
            (17, 20),
            (14, 22),
            (10, 15),
            (5, 19),
            (5, 2),
        ]],
        _ => return false,
    };
    let pen = CreatePen(PS_SOLID, (side / 14).max(1), rgb(style.rgb()));
    if pen.is_null() {
        return false;
    }
    let old = SelectObject(dc, pen);
    let x = |i| rect.left + (rect.right - rect.left - side) / 2 + (i * side + 12) / 24;
    let y = |i| rect.top + (rect.bottom - rect.top - side) / 2 + (i * side + 12) / 24;
    for path in paths {
        MoveToEx(dc, x(path[0].0), y(path[0].1), null_mut());
        for &(a, b) in &path[1..] {
            LineTo(dc, x(a), y(b));
        }
    }
    SelectObject(dc, old);
    DeleteObject(pen);
    true
}
impl Drop for NativeIcons {
    fn drop(&mut self) {
        for (_, font) in self.fonts.get_mut().drain() {
            if !font.is_null() {
                unsafe { DeleteObject(font) };
            }
        }
    }
}

/// The large and small icon for the title bar and the taskbar: the first icon
/// among the resources of the running executable. Null without one, which keeps
/// the system's default.
pub(super) fn of_application() -> [HICON; 2] {
    // The window classes keep the icons for the life of the process.
    static ICONS: std::sync::OnceLock<[usize; 2]> = std::sync::OnceLock::new();
    ICONS
        .get_or_init(|| {
            std::env::current_exe().map_or([0; 2], |path| unsafe {
                of_executable(&path).map(|icon| icon as usize)
            })
        })
        .map(|icon| icon as HICON)
}

unsafe fn of_executable(path: &std::path::Path) -> [HICON; 2] {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let [mut large, mut small] = [null_mut(); 2];
    windows_sys::Win32::UI::Shell::ExtractIconExW(path.as_ptr(), 0, &mut large, &mut small, 1);
    [large, small]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_executable_gives_both_sizes_of_its_first_icon() {
        unsafe {
            let windows = std::env::var_os("SystemRoot").unwrap();
            let shell = std::path::Path::new(&windows).join("explorer.exe");
            for icon in of_executable(&shell) {
                assert!(!icon.is_null());
                DestroyIcon(icon);
            }
            assert_eq!(
                of_executable(std::path::Path::new("missing.exe")),
                [null_mut(); 2]
            );
        }
    }

    #[test]
    fn cached_single_symbols_match_native_centering_and_clipping() {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, 80, 80);
            let old = SelectObject(dc, bitmap);
            let icons = NativeIcons::default();
            let pixels = || {
                let mut data = [0u32; 80 * 80];
                let mut info = BITMAPINFO::default();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = 80;
                info.bmiHeader.biHeight = -80;
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                SelectObject(dc, old);
                assert_eq!(
                    GetDIBits(
                        dc,
                        bitmap,
                        0,
                        80,
                        data.as_mut_ptr().cast(),
                        &mut info,
                        DIB_RGB_COLORS
                    ),
                    80
                );
                SelectObject(dc, bitmap);
                data.map(|rgb| rgb & 0xffffff)
            };
            SetBkMode(dc, TRANSPARENT as i32);
            let mut cases = 0;
            for face in [Face::Fluent, Face::Mdl2] {
                for glyph in [0xe8b7, 0xe8d5, 0xe721, 0xe753, 0xe72e] {
                    if !icons.probe(dc, face, glyph) {
                        continue;
                    }
                    for side in [14, 17, 20, 24, 25, 30, 35, 40, 48, 60] {
                        let font = icons.font(face, side * 3 / 4);
                        let old_font = SelectObject(dc, font);
                        // Adjacent icon sizes can use the same font size.
                        let before = icons.extents.borrow().len();
                        let new_size = !icons.extents.borrow().contains_key(&(font, glyph));
                        for (x, y, ex, ey, ink) in [
                            (2, 4, 0, 0, 0x111111),
                            (5, 3, 3, 1, 0x5511bb),
                            (3, 6, 0, 5, 0x288aff),
                        ] {
                            let mut rect = RECT {
                                left: x,
                                top: y,
                                right: x + side + ex,
                                bottom: y + side + ey,
                            };
                            SetTextColor(dc, ink);
                            PatBlt(dc, 0, 0, 80, 80, WHITENESS);
                            DrawTextW(
                                dc,
                                &glyph,
                                1,
                                &mut rect,
                                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                            );
                            let expected = pixels();
                            PatBlt(dc, 0, 0, 80, 80, WHITENESS);
                            if icons.draw_symbol(dc, font, glyph, rect) {
                                cases += 1;
                                assert!(
                                    expected == pixels(),
                                    "{face:?} {glyph:x} at {side} with {ex}x{ey} extra"
                                );
                            }
                        }
                        assert_eq!(icons.extents.borrow().len(), before + usize::from(new_size));
                        assert!(!icons.draw_symbol(
                            dc,
                            font,
                            glyph,
                            RECT {
                                right: 1,
                                bottom: 1,
                                ..Default::default()
                            }
                        ));
                        SelectObject(dc, old_font);
                    }
                }
            }
            assert!(cases >= 30);
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }

    #[test]
    fn platform_glyphs_use_only_native_private_use_codepoints() {
        for &icon in Icon::ALL {
            let (fluent, mdl2) = glyphs(Some(icon));
            assert_ne!((fluent, mdl2), glyphs(None), "{}", icon.as_str());
            for codepoint in [fluent, mdl2] {
                assert!((0xe000..=0xf8ff).contains(&codepoint), "{}", icon.as_str());
            }
        }
    }
}
