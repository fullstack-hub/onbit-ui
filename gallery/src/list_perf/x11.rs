//! CPUI uses winit's XInput2 events. Only use XTEST on an explicitly
//! selected isolated display, with this process focused and under the pointer.
use std::cell::RefCell;
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, xtest},
    rust_connection::RustConnection,
};

struct Driver {
    x: RustConnection,
    pid: Atom,
    fraction: i32,
}
impl Driver {
    fn open() -> Option<Self> {
        let (x, _) = x11rb::connect(None).ok()?;
        let pid = x
            .intern_atom(false, b"_NET_WM_PID")
            .ok()?
            .reply()
            .ok()?
            .atom;
        Some(Self {
            x,
            pid,
            fraction: 0,
        })
    }
    fn send(&mut self, rows: i32) -> Result<(), Box<dyn std::error::Error>> {
        let window = self.x.get_input_focus()?.reply()?.focus;
        if window <= 1 {
            return Ok(());
        }
        let pid = self
            .x
            .get_property(false, window, self.pid, AtomEnum::CARDINAL, 0, 1)?
            .reply()?;
        if pid.value32().and_then(|mut p| p.next()) != Some(std::process::id()) {
            return Ok(());
        }
        let pointer = self.x.query_pointer(window)?.reply()?;
        let size = self.x.get_geometry(window)?.reply()?;
        if !pointer.same_screen
            || pointer.win_x < 0
            || pointer.win_y < 0
            || pointer.win_x as u16 >= size.width
            || pointer.win_y as u16 >= size.height
        {
            return Ok(());
        }
        // Do not send a flood of wheel clicks to emulate an instantaneous jump.
        if rows.abs() > 120 {
            return Ok(());
        }
        self.fraction += rows * 48;
        let detents = self.fraction / 40;
        self.fraction %= 40;
        let button = if detents > 0 { 5 } else { 4 };
        for _ in 0..detents.abs() {
            for event in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] {
                xtest::fake_input(&self.x, event, button, 0, 0, 0, 0, 0)?;
            }
        }
        self.x.flush()?;
        Ok(())
    }
}
pub(super) fn wheel(rows: i32) {
    thread_local! {static DRIVER:RefCell<Option<Driver>>=RefCell::new(Driver::open());}
    DRIVER.with_borrow_mut(|state| {
        if let Some(driver) = state {
            let _ = driver.send(rows);
        }
    });
}
