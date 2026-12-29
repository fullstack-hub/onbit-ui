//! CPUI uses winit's XInput2 events. Only use XTEST on an explicitly
//! selected isolated display, with this process focused and under the pointer.
use std::cell::RefCell;
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, xtest},
    rust_connection::RustConnection,
};

#[derive(Default)]
struct Wheel {
    offset: i32,
}

impl Wheel {
    fn clicks(&mut self, rows: i32, count: usize) -> i32 {
        // CPUI floors offset / 48 to find the first row. Round up to
        // reach it with whole 40 px clicks, except when returning to
        // the very top, where we must clear the remaining partial row.
        let target = (self.offset / 48 + rows) * 48;
        let delta = target - self.offset;
        let clicks = if target == 0 {
            delta.div_euclid(40)
        } else {
            -(-delta).div_euclid(40)
        };
        self.offset = (self.offset + clicks * 40).clamp(0, (count as i32 - 12) * 48);
        clicks
    }
}

struct Driver {
    x: RustConnection,
    pid: Atom,
    wheel: Wheel,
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
            wheel: Wheel::default(),
        })
    }
    fn send(&mut self, rows: i32, count: usize) -> Result<(), Box<dyn std::error::Error>> {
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
        let detents = self.wheel.clicks(rows, count);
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
pub(super) fn wheel(rows: i32, count: usize) {
    thread_local! {static DRIVER:RefCell<Option<Driver>>=RefCell::new(Driver::open());}
    DRIVER.with_borrow_mut(|state| {
        if let Some(driver) = state {
            let _ = driver.send(rows, count);
        }
    });
}

#[test]
fn detents_reach_each_requested_first_row_across_turns() {
    for rows in super::COUNTS {
        let bottom = (rows as i32 - 12) * 48;
        for stride in [1, 6] {
            for skip in [1, 2, 3, 4, 5, 8] {
                let mut wheel = Wheel::default();
                let (mut distance, mut at, mut offset) = (0, 0, 0);
                for slot in (skip..=2400).step_by(skip as usize) {
                    let (d, target) = super::stats::route(distance, slot * stride, rows);
                    let clicks = wheel.clicks(target - at, rows);
                    offset = (offset + clicks * 40).clamp(0, bottom);
                    assert_eq!(
                        offset / 48,
                        target,
                        "rows={rows}, slot={slot}, stride={stride}, skip={skip}"
                    );
                    if target == 0 || target * 48 == bottom {
                        assert_eq!(offset, target * 48);
                    }
                    distance = d;
                    at = target;
                }
            }
        }
    }
}
