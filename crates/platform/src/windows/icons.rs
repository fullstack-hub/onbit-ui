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
        Some(Icon::GameController) => (0xe967, 0xe967), // GameConsole
        Some(Icon::Settings) => (0xe713, 0xe713),     // Settings / Setting
        Some(Icon::Globe) => (0xe774, 0xe774),        // Globe
        Some(Icon::Home) => (0xe80f, 0xe80f),         // Home
        Some(Icon::RemoteFolder) => (0xe8b7, 0xe8b7), // Folder with cloud badge
        Some(Icon::CloudDownload) => (0xe753, 0xe753), // Cloud, with download badge
        Some(Icon::Info) => (0xe946, 0xe946),         // Info
        Some(Icon::InternalDrive) => (0xeda2, 0xeda2), // HardDrive
        Some(Icon::Key) => (0xee7e, 0xe8d7),          // FIDOPasskey / Permissions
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

    pub(super) unsafe fn draw(&self, dc: HDC, name: &str, style: Style, rect: RECT) {
        let side = (rect.right - rect.left).min(rect.bottom - rect.top).max(1);
        let icon_name = Icon::from_name(name);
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
                let old = SelectObject(dc, font);
                SetTextColor(dc, rgb(style.rgb()));
                DrawTextW(
                    dc,
                    &codepoint,
                    1,
                    &mut main,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                SelectObject(dc, old);
                if let Some(codepoint) = badge {
                    let badge_font = self.font(face, (side * 2 / 5).max(1));
                    if !badge_font.is_null() && self.probe(dc, face, codepoint) {
                        let old = SelectObject(dc, badge_font);
                        let mut badge_rect = RECT {
                            left: rect.left + side * 3 / 5,
                            top: rect.top + side * 3 / 5,
                            right: rect.left + side,
                            bottom: rect.top + side,
                        };
                        DrawTextW(
                            dc,
                            &codepoint,
                            1,
                            &mut badge_rect,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );
                        SelectObject(dc, old);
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

impl Drop for NativeIcons {
    fn drop(&mut self) {
        for (_, font) in self.fonts.get_mut().drain() {
            if !font.is_null() {
                unsafe { DeleteObject(font) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
