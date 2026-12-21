use std::cell::RefCell;

// TrackPopupMenu and MessageBox pump WM_PAINT while dispatch is on the
// stack. Paint must be able to read the previous scene, but another action
// must not mutate that scene until the first action returns.
pub(crate) fn with_paintable_host<H, T>(
    slot: &RefCell<Option<H>>,
    prepare: impl FnOnce(&mut H) -> T,
    dispatch: impl FnOnce(&H),
    finish: impl FnOnce(&mut H, T),
) {
    let saved = {
        let Ok(mut state) = slot.try_borrow_mut() else {
            return;
        };
        let Some(host) = state.as_mut() else { return };
        prepare(host)
    };
    if let Some(host) = slot.borrow().as_ref() {
        dispatch(host);
    }
    if let Some(host) = slot.borrow_mut().as_mut() {
        finish(host, saved);
    }
}

#[test]
fn nested_paint_sees_scene_but_cannot_dispatch_another_action() {
    let slot = RefCell::new(Some((0, RefCell::new(false))));
    with_paintable_host(
        &slot,
        |host| {
            host.0 = 1;
            "trigger"
        },
        |host| {
            let mut app = host.1.borrow_mut();
            assert_eq!(slot.try_borrow().unwrap().as_ref().unwrap().0, 1);
            with_paintable_host(&slot, |_| panic!("nested activation"), |_| {}, |_, ()| {});
            *app = true;
        },
        |host, trigger| {
            assert_eq!(trigger, "trigger");
            assert!(*host.1.get_mut());
            host.0 = 2;
        },
    );
    assert_eq!(slot.into_inner().unwrap().0, 2);
}
