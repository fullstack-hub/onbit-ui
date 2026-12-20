#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
use mac as backend;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;
#[cfg(target_os = "linux")]
mod linux;
pub use backend::run;
#[cfg(feature = "diagnostics")]
pub use backend::{benchmark, verify};
#[cfg(target_os = "linux")]
use linux as backend;
mod pointer;
pub mod services;
