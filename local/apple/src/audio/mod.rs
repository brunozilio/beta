#[cfg(not(target_os = "macos"))]
mod absent;
#[cfg(target_os = "macos")]
mod queue;
#[cfg(target_os = "macos")]
mod sound;
#[cfg(target_os = "macos")]
mod unit;

#[cfg(not(target_os = "macos"))]
pub use absent::{Duplex, Speaker};
#[cfg(target_os = "macos")]
pub use queue::Speaker;
#[cfg(target_os = "macos")]
pub use unit::Duplex;
