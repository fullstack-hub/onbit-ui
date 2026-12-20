#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::run;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::run;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::run;

#[cfg(target_os = "macos")]
pub use mac::{benchmark, verify};
