//! Desktop services shared by the three native backends.
//! Clipboard and menu functions are called on the application's UI thread.

#[cfg(target_os = "linux")]
#[path = "services/linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "services/mac.rs"]
mod os;
#[cfg(windows)]
#[path = "services/windows.rs"]
mod os;

pub fn copy_text(text: &str) -> Result<(), String> {
    if text.contains('\0') {
        return Err("클립보드에 NUL 문자가 있는 텍스트를 넣을 수 없습니다.".into());
    }
    os::copy_text(text)
}

pub fn paste_text() -> Result<String, String> {
    os::paste_text()
}

/// Requests asynchronous speech using the operating system's local speech service.
pub fn speak(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.contains('\0') {
        return Err("읽을 텍스트를 확인하십시오.".into());
    }
    os::speak(text)
}

/// Posts an accessibility announcement through the native UI backend.
pub fn announce(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.contains('\0') {
        return Err("알릴 내용을 입력하십시오.".into());
    }
    os::announce(text)
}

/// Opens a native menu for the current pointer interaction and returns the
/// zero-based selection. Dismissal and an unavailable menu both return None.
pub fn popup_menu(labels: &[&str]) -> Option<usize> {
    if labels.is_empty() || labels.iter().any(|label| label.contains('\0')) {
        return None;
    }
    os::popup_menu(labels)
}

#[cfg(any(windows, target_os = "macos"))]
fn pipe_speech(mut command: std::process::Command, text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut process = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("텍스트 읽기를 시작할 수 없습니다. {error}"))?;
    let input = text.as_bytes().to_vec();
    std::thread::spawn(move || {
        if let Some(mut stdin) = process.stdin.take() {
            let _ = stdin.write_all(&input);
        }
        let _ = process.wait();
    });
    Ok(())
}

/// Opens a system chooser. Cancellation preserves the current attachment.
pub fn pick_file() -> Result<Option<std::path::PathBuf>, String> {
    os::pick_file()
}

/// Round-trip a known string using a temporary selection where supported.
pub fn check_clipboard() -> Result<(), String> {
    os::check_clipboard()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_does_not_start_desktop_services() {
        assert!(copy_text("ab\0cd").is_err());
        assert!(speak("").is_err());
        assert!(speak("ab\0cd").is_err());
        assert!(announce("").is_err());
        assert!(announce("ab\0cd").is_err());
        assert_eq!(popup_menu(&[]), None);
        assert_eq!(popup_menu(&["ab\0cd"]), None);
    }
}
