use super::*;
use crate::tray::{Command, Entry, menu};
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::UI::Shell::*;

const TRAY_MESSAGE: u32 = WM_APP + 33;
const ICON_ID: u32 = 1;
// Defined as NIN_SELECT | NINF_KEY in shellapi.h.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

struct Tray {
    config: TrayConfig,
    data: NOTIFYICONDATAW,
    owns_icon: bool,
    registered: bool,
    version4: bool,
    taskbar_created: u32,
}

thread_local! { static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) }; }

unsafe fn register(data: &NOTIFYICONDATAW) -> (bool, bool) {
    let registered =
        Shell_NotifyIconW(NIM_ADD, data) != 0 || Shell_NotifyIconW(NIM_MODIFY, data) != 0;
    let version4 = registered && Shell_NotifyIconW(NIM_SETVERSION, data) != 0;
    (registered, version4)
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.registered {
                Shell_NotifyIconW(NIM_DELETE, &self.data);
            }
            if self.owns_icon {
                DestroyIcon(self.data.hIcon);
            }
        }
    }
}

pub(super) unsafe fn install(hwnd: HWND, config: TrayConfig, title: &str) -> bool {
    let mut icon = null_mut();
    if let Ok(executable) = std::env::current_exe() {
        let path: Vec<_> = executable.as_os_str().encode_wide().chain([0]).collect();
        ExtractIconExW(path.as_ptr(), 0, null_mut(), &mut icon, 1);
    }
    let owns_icon = !icon.is_null();
    if !owns_icon {
        icon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: TRAY_MESSAGE,
        hIcon: icon,
        Anonymous: NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        },
        ..Default::default()
    };
    let mut tip = data.szTip[..127].iter_mut();
    for ch in title.chars() {
        let mut utf16 = [0_u16; 2];
        let units = ch.encode_utf16(&mut utf16);
        if tip.len() < units.len() {
            break;
        }
        for (dest, component) in tip.by_ref().zip(units) {
            *dest = *component;
        }
    }
    let (registered, version4) = register(&data);
    let hidden = config.start_hidden && registered;
    let tray = Tray {
        config,
        data,
        owns_icon,
        registered,
        version4,
        taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
    };
    TRAY.with(|slot| *slot.borrow_mut() = Some(tray));
    hidden
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    match msg {
        WM_DESTROY => {
            let tray = TRAY.with(|slot| slot.borrow_mut().take());
            drop(tray);
            None
        }
        WM_CLOSE
            if TRAY.with(|slot| slot.borrow().as_ref().is_some_and(|tray| tray.registered)) =>
        {
            ShowWindow(hwnd, SW_HIDE);
            Some(0)
        }
        TRAY_MESSAGE => {
            let version4 = TRAY.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .filter(|tray| tray.registered)
                    .map(|tray| tray.version4)
            });
            match version4 {
                Some(true) if ((lp >> 16) & 0xffff) as u32 == ICON_ID => match (lp & 0xffff) as u32
                {
                    NIN_SELECT | NIN_KEYSELECT => events::activate_window(hwnd),
                    WM_CONTEXTMENU => popup(
                        hwnd,
                        Some(POINT {
                            x: wp as i16 as i32,
                            y: (wp >> 16) as i16 as i32,
                        }),
                    ),
                    _ => {}
                },
                Some(false) if wp as u32 == ICON_ID => match lp as u32 {
                    WM_LBUTTONUP => events::activate_window(hwnd),
                    WM_RBUTTONUP => popup(hwnd, None),
                    _ => {}
                },
                _ => {}
            }
            Some(0)
        }
        _ => {
            let (data, was_registered) = TRAY.with(|slot| {
                let tray = slot.borrow();
                let tray = tray
                    .as_ref()
                    .filter(|tray| tray.taskbar_created != 0 && tray.taskbar_created == msg)?;
                Some((tray.data, tray.registered))
            })?;
            let (registered, version4) = register(&data);
            TRAY.with(|slot| {
                if let Some(tray) = slot.borrow_mut().as_mut() {
                    tray.registered = registered;
                    tray.version4 = version4;
                }
            });
            let lost = was_registered && !registered;
            if lost && IsWindowVisible(hwnd) == 0 {
                events::activate_window(hwnd);
            }
            Some(0)
        }
    }
}

unsafe fn popup(hwnd: HWND, anchor: Option<POINT>) {
    let Some(config) = TRAY.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|tray| tray.registered)
            .map(|tray| tray.config.clone())
    }) else {
        return;
    };
    let Some(entries) = HOST.with(|slot| {
        let host = slot.try_borrow().ok()?;
        let app = host.as_ref()?.app.try_borrow().ok()?;
        Some(menu(&config, &**app))
    }) else {
        return;
    };

    let native = CreatePopupMenu();
    if native.is_null() {
        return;
    }
    for (index, entry) in entries.iter().enumerate() {
        match entry {
            Entry::Separator => {
                AppendMenuW(native, MF_SEPARATOR, 0, null());
            }
            Entry::Item { label, command } => {
                // Ampersands are literal in caller-provided translations.
                let text = wide(&label.replace('&', "&&"));
                let flags = if command.is_some() {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                };
                AppendMenuW(native, flags, index + 1, text.as_ptr());
            }
        }
    }
    let point = anchor.unwrap_or_else(|| {
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        point
    });
    SetForegroundWindow(hwnd);
    let selection = TrackPopupMenu(
        native,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(native);
    if IsWindow(hwnd) == 0 {
        return;
    }
    // The shell needs a message after menu tracking to dismiss later invocations.
    PostMessageW(hwnd, WM_NULL, 0, 0);
    let Some(Entry::Item {
        command: Some(command),
        ..
    }) = selection
        .checked_sub(1)
        .and_then(|index| entries.get(index as usize))
    else {
        if let Some(data) = TRAY.with(|slot| slot.borrow().as_ref().map(|tray| tray.data)) {
            Shell_NotifyIconW(NIM_SETFOCUS, &data);
        }
        return;
    };
    match command {
        Command::Open => events::activate_window(hwnd),
        Command::Quit => {
            DestroyWindow(hwnd);
        }
        Command::App(id) => HOST.with(|slot| {
            crate::dispatch::with_paintable_host(
                slot,
                |_| (),
                |host| host.app.borrow_mut().tray_command(id),
                |host, ()| {
                    if IsWindow(hwnd) != 0 {
                        host.render(hwnd);
                    }
                },
            );
        }),
    }
}
