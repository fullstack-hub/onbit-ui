use gtk4::{self as gtk, gdk, glib, prelude::*};
use onbit_core::{MenuItem, media::Raster};

pub(super) unsafe fn focused_control(window: usize) -> Option<usize> {
    let window: gtk::Window =
        unsafe { glib::translate::from_glib_none(window as *mut gtk::ffi::GtkWindow) };
    let focus = GtkWindowExt::focus(&window)?;
    (focus.has_focus() && focus.is_sensitive()).then_some(focus.as_ptr() as usize)
}

fn clipboard() -> Result<gdk::Clipboard, String> {
    gdk::Display::default()
        .map(|d| d.clipboard())
        .ok_or_else(|| "디스플레이가 없습니다.".to_string())
}
pub(super) fn copy_text(text: &str) -> Result<(), String> {
    clipboard()?.set_text(text);
    Ok(())
}
pub(super) fn paste_text() -> Result<String, String> {
    glib::MainContext::default()
        .block_on(clipboard()?.read_text_future())
        .map_err(|e| e.to_string())?
        .map(|v| v.to_string())
        .ok_or_else(|| "텍스트가 없습니다.".into())
}
pub(super) fn copy_image(r: &Raster) -> Result<(), String> {
    clipboard()?.set_texture(&crate::linux::controls::texture(r));
    Ok(())
}
fn rgba(p: &mut [u8]) {
    for pixel in p.chunks_exact_mut(4) {
        let [a, r, g, b] = u32::from_ne_bytes(pixel.try_into().unwrap()).to_be_bytes();
        let channel = |v: u8| {
            if a == 0 {
                0
            } else {
                ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
            }
        };
        pixel.copy_from_slice(&[channel(r), channel(g), channel(b), a]);
    }
}
pub(super) fn paste_image() -> Result<Raster, String> {
    let texture = glib::MainContext::default()
        .block_on(clipboard()?.read_texture_future())
        .map_err(|e| e.to_string())?
        .ok_or("그림이 없습니다.")?;
    let (w, h) = (texture.width() as usize, texture.height() as usize);
    let mut buf = vec![0; w * h * 4];
    texture.download(&mut buf, w * 4);
    rgba(&mut buf);
    Raster::from_rgba(w, h, buf).map_err(|e| format!("{e:?}"))
}
pub(super) fn popup_menu(labels: &[&str]) -> Option<usize> {
    let items = labels
        .iter()
        .enumerate()
        .map(|(i, l)| MenuItem::new(i.to_string(), *l))
        .collect::<Vec<_>>();
    super::context_menu(&items, None)?.parse().ok()
}
pub(super) fn announce(text: &str) -> Result<(), String> {
    let w = crate::linux::active().ok_or("활성 창이 없습니다.")?;
    crate::linux::controls::speak(&w, text, false);
    Ok(())
}
pub(super) fn pick_file() -> Result<Option<std::path::PathBuf>, String> {
    let d = gtk::FileChooserNative::new(
        None,
        crate::linux::active().as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let ok = glib::MainContext::default().block_on(d.run_future()) == gtk::ResponseType::Accept;
    let path = d.file().and_then(|f| f.path());
    d.destroy();
    if ok && path.is_none() {
        return Err("로컬 경로가 없습니다.".into());
    }
    Ok(path.filter(|_| ok))
}
pub(super) fn check_clipboard() -> Result<(), String> {
    let c = clipboard()?;
    if !c.formats().mime_types().is_empty() {
        return Err("비어 있는 테스트 클립보드가 필요합니다.".into());
    }
    let s = "Onbit 한글 19";
    copy_text(s)?;
    let result = paste_text();
    c.set_content(None::<&gdk::ContentProvider>)
        .map_err(|e| e.to_string())?;
    if result? == s {
        Ok(())
    } else {
        Err("클립보드 값 불일치".into())
    }
}
pub(super) fn confirm(
    title: &str,
    message: &str,
    accept: &str,
    cancel: &str,
) -> Result<bool, String> {
    let d = gtk::MessageDialog::builder()
        .modal(true)
        .text(title)
        .secondary_text(message)
        .build();
    d.set_transient_for(crate::linux::active().as_ref());
    d.add_button(cancel, gtk::ResponseType::Cancel);
    d.add_button(accept, gtk::ResponseType::Accept);
    let ok = glib::MainContext::default().block_on(d.run_future()) == gtk::ResponseType::Accept;
    d.close();
    Ok(ok)
}
#[test]
fn converts_premultiplied_argb() {
    let mut buf = 0x80402000u32.to_ne_bytes();
    rgba(&mut buf);
    assert_eq!(buf, [128, 64, 0, 128]);
}
