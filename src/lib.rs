//! Naru UI는 Rust 화면 모델을 운영체제의 기본 컨트롤에 연결합니다.
pub use naru_core::*;
pub use naru_platform::run;

pub use naru_platform::services;
#[cfg(feature = "diagnostics")]
pub use naru_platform::{benchmark, verify};
