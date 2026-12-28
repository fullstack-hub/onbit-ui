//! UI Automation elements for described surfaces and live regions.
//!
//! A surface answers for its own window. A live region has an empty child
//! window of its own, whose name is the spoken text.
use super::*;
use onbit_core::{Politeness, SurfaceRole};
use std::{ffi::c_void, sync::Mutex};
use windows::{
    Win32::{
        Foundation::{LPARAM as ComLparam, WPARAM as ComWparam},
        System::Variant::VARIANT,
        UI::Accessibility::*,
    },
    core::{BOOL, BSTR, IUnknown, IUnknownImpl, Interface},
};

#[derive(Clone)]
struct Element {
    hwnd: isize,
    /// Owner and key of a live region.
    region: Option<(isize, String)>,
    control: UIA_CONTROLTYPE_ID,
    name: String,
    value: String,
    live: Option<Politeness>,
}

static ELEMENTS: Mutex<Vec<Element>> = Mutex::new(Vec::new());

fn elements() -> std::sync::MutexGuard<'static, Vec<Element>> {
    ELEMENTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn element(hwnd: isize) -> Option<Element> {
    elements().iter().find(|e| e.hwnd == hwnd).cloned()
}

fn forget(hwnd: isize) -> bool {
    let mut elements = elements();
    let before = elements.len();
    elements.retain(|e| e.hwnd != hwnd);
    elements.len() != before
}

fn put(next: Element) {
    forget(next.hwnd);
    elements().push(next);
}

fn com(hwnd: HWND) -> ComWindow {
    ComWindow(hwnd.cast())
}

const LIVE_CLASS: windows_sys::core::PCWSTR = windows_sys::core::w!("OnbitLiveRegion");

pub(super) unsafe extern "system" fn element_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if msg == WM_GETOBJECT && lp as i32 == UiaRootObjectId && element(hwnd as isize).is_some() {
        let provider: IRawElementProviderSimple = Provider(hwnd as isize).into();
        return UiaReturnRawElementProvider(com(hwnd), ComWparam(wp), ComLparam(lp), &provider).0;
    }
    if msg == WM_DESTROY && forget(hwnd as isize) {
        UiaReturnRawElementProvider(com(hwnd), ComWparam(0), ComLparam(0), None);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe extern "system" fn live_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => element_proc(hwnd, msg, wp, lp),
    }
}

unsafe fn create_region(owner: HWND) -> HWND {
    let instance = GetModuleHandleW(null());
    // Fails harmlessly when the class exists.
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(live_proc),
        hInstance: instance,
        lpszClassName: LIVE_CLASS,
        ..Default::default()
    });
    let hwnd = CreateWindowExW(
        0,
        LIVE_CLASS,
        null(),
        WS_CHILD | WS_VISIBLE,
        0,
        0,
        0,
        0,
        owner,
        null_mut(),
        instance,
        null(),
    );
    // Below every control, so that the order of those stays as it was.
    if !hwnd.is_null() {
        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    hwnd
}

pub(super) unsafe fn sync(owner: HWND, ui: &Ui) {
    let (surfaces, regions) = crate::accessibility::plan(ui);
    for surface in surfaces {
        let NativeHandle::Win32(handle) = surface.handle else {
            continue;
        };
        let hwnd = handle.as_ptr() as isize;
        let previous = element(hwnd);
        let Some(description) = surface.description else {
            forget(hwnd);
            continue;
        };
        put(Element {
            hwnd,
            region: None,
            control: match description.role {
                SurfaceRole::Image => UIA_ImageControlTypeId,
                SurfaceRole::Group => UIA_GroupControlTypeId,
                SurfaceRole::TextArea => UIA_DocumentControlTypeId,
            },
            name: description.label,
            value: description.value.clone(),
            live: None,
        });
        if surface.value_changed {
            #[cfg(test)]
            tests::VALUE_CHANGES.set(tests::VALUE_CHANGES.get() + 1);
            let provider: IRawElementProviderSimple = Provider(hwnd).into();
            let old = previous.map_or_else(String::new, |e| e.value);
            let _ = UiaRaiseAutomationPropertyChangedEvent(
                &provider,
                UIA_ValueValuePropertyId,
                &VARIANT::from(BSTR::from(old)),
                &VARIANT::from(BSTR::from(description.value)),
            );
        }
    }
    let owned = |key: &str| {
        let region = Some((owner as isize, key.to_owned()));
        elements()
            .iter()
            .find(|e| e.region == region)
            .map(|e| e.hwnd as HWND)
    };
    for key in &regions.removed {
        // The lock is released before the window is destroyed.
        let hwnd = owned(key);
        if let Some(hwnd) = hwnd {
            DestroyWindow(hwnd);
        }
    }
    for live in regions.current {
        let region = live.region;
        let existing = owned(&region.key);
        let hwnd = existing.unwrap_or_else(|| create_region(owner));
        if hwnd.is_null() {
            continue;
        }
        put(Element {
            hwnd: hwnd as isize,
            region: Some((owner as isize, region.key)),
            control: UIA_TextControlTypeId,
            name: region.text,
            value: String::new(),
            live: Some(region.politeness),
        });
        if live.speak {
            #[cfg(test)]
            tests::SPOKEN.set(tests::SPOKEN.get() + 1);
            let provider: IRawElementProviderSimple = Provider(hwnd as isize).into();
            let _ = UiaRaiseAutomationEvent(&provider, UIA_LiveRegionChangedEventId);
        }
    }
}

#[windows::core::implement(IRawElementProviderSimple, IValueProvider)]
struct Provider(isize);

impl Provider {
    fn element(&self) -> windows::core::Result<Element> {
        element(self.0).ok_or_else(|| {
            windows::core::Error::from_hresult(windows::core::HRESULT(
                UIA_E_ELEMENTNOTAVAILABLE as i32,
            ))
        })
    }
}

impl IRawElementProviderSimple_Impl for Provider_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
        if pattern == UIA_ValuePatternId && !self.element()?.value.is_empty() {
            let value: IValueProvider = self.to_interface();
            return value.cast();
        }
        // Success with no object means that the pattern is not supported.
        Err(windows::core::Error::empty())
    }

    #[allow(non_upper_case_globals)]
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> windows::core::Result<VARIANT> {
        let element = self.element()?;
        Ok(match property {
            UIA_ControlTypePropertyId => VARIANT::from(element.control.0),
            UIA_NamePropertyId => VARIANT::from(BSTR::from(element.name)),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => VARIANT::from(true),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(false),
            // The window of a live region has no area.
            UIA_IsOffscreenPropertyId if element.live.is_some() => VARIANT::from(false),
            UIA_LiveSettingPropertyId => match element.live {
                Some(Politeness::Polite) => VARIANT::from(Polite.0),
                Some(Politeness::Assertive) => VARIANT::from(Assertive.0),
                None => VARIANT::default(),
            },
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> windows::core::Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(ComWindow(self.0 as *mut c_void)) }
    }
}

impl IValueProvider_Impl for Provider_Impl {
    fn SetValue(&self, _: &windows::core::PCWSTR) -> windows::core::Result<()> {
        Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            UIA_E_ELEMENTNOTENABLED as i32,
        )))
    }

    fn Value(&self) -> windows::core::Result<BSTR> {
        Ok(BSTR::from(self.element()?.value))
    }

    fn IsReadOnly(&self) -> windows::core::Result<BOOL> {
        Ok(true.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };

    thread_local! {
        pub(super) static SPOKEN: Cell<usize> = const { Cell::new(0) };
        pub(super) static VALUE_CHANGES: Cell<usize> = const { Cell::new(0) };
    }

    type Screen = Rc<RefCell<(String, String, Politeness)>>;

    struct Model(Screen);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Accessibility"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let (value, status, politeness) = &*self.0.borrow();
            let mut ui = Ui::default();
            ui.native_surface([0, 0, 200, 100], "grid");
            ui.surface_accessibility("grid", SurfaceRole::TextArea, "Screen", value);
            ui.live_region("status", status, *politeness);
            ui
        }
    }

    /// Control type, name, value and live setting as a UI Automation client
    /// reads them. The window thread answers while the client waits.
    unsafe fn read(hwnd: HWND) -> (i32, String, String, i32) {
        let hwnd = hwnd as isize;
        let client = std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let element = automation
                .ElementFromHandle(ComWindow(hwnd as *mut c_void))
                .unwrap();
            let value = element
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .map_or_else(
                    |_| String::new(),
                    |pattern| pattern.CurrentValue().unwrap().to_string(),
                );
            let live = element
                .cast::<IUIAutomationElement5>()
                .and_then(|element| element.CurrentLiveSetting())
                .map_or(-1, |setting| setting.0);
            (
                element.CurrentControlType().unwrap().0,
                element.CurrentName().unwrap().to_string(),
                value,
                live,
            )
        });
        let mut message = MSG::default();
        while !client.is_finished() {
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        client.join().unwrap()
    }

    #[test]
    fn a_client_reads_the_surface_and_a_live_region_speaks_once() {
        let screen: Screen = Rc::new(RefCell::new((
            "$ ls".into(),
            "Connected".into(),
            Politeness::Polite,
        )));
        with_window(Model(screen.clone()), false, |hwnd| unsafe {
            let render = || HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            let child = |class| FindWindowExW(hwnd, null_mut(), class, null());
            let grid = child(SURFACE_CLASS);
            let status = child(LIVE_CLASS);
            assert!(!grid.is_null() && !status.is_null());
            assert_eq!(SPOKEN.get(), 1);
            render();
            assert_eq!((SPOKEN.get(), VALUE_CHANGES.get()), (1, 0));
            assert_eq!(
                read(grid),
                (
                    UIA_DocumentControlTypeId.0,
                    "Screen".into(),
                    "$ ls".into(),
                    0
                )
            );
            let (_, name, _, live) = read(status);
            assert_eq!((name.as_str(), live), ("Connected", Polite.0));

            *screen.borrow_mut() = ("$ pwd".into(), "Lost".into(), Politeness::Assertive);
            render();
            assert_eq!((SPOKEN.get(), VALUE_CHANGES.get()), (2, 1));
            assert_eq!(read(grid).2, "$ pwd");
            let (_, name, _, live) = read(status);
            assert_eq!((name.as_str(), live), ("Lost", Assertive.0));
            assert_eq!(child(LIVE_CLASS), status);
        });
    }
}

// Owner-drawn images have no HWND. Expose a child provider only for named
// pictures, independently of the live regions used for announcements.
#[cfg(any(feature = "svg", feature = "png"))]
pub(super) unsafe fn images(owner: HWND, ui: &Ui) {
    let mut existing: Vec<_> = elements()
        .iter()
        .filter(|e| {
            e.control == UIA_ImageControlTypeId
                && e.region
                    .as_ref()
                    .is_some_and(|(window, _)| *window == owner as isize)
        })
        .map(|e| e.hwnd as HWND)
        .collect();
    for item in &ui.items {
        if !matches!(item.kind, Kind::Image(_)) || item.text.is_empty() {
            continue;
        }
        let hwnd = existing.pop().unwrap_or_else(|| create_region(owner));
        if hwnd.is_null() {
            continue;
        }
        // WS_CLIPCHILDREN would erase the image under a nonempty child.
        // As for live regions, the provider has no painted rectangle.
        put(Element {
            hwnd: hwnd as isize,
            region: Some((owner as isize, String::new())),
            control: UIA_ImageControlTypeId,
            name: item.text.clone(),
            value: String::new(),
            live: None,
        });
    }
    for hwnd in existing {
        DestroyWindow(hwnd);
    }
}
