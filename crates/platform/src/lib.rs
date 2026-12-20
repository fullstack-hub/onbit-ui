#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::run;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{benchmark, run, verify};
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{benchmark, run, verify};

#[cfg(target_os = "macos")]
pub use mac::{benchmark, verify};
pub mod services;

mod pointer;

pub mod video;
