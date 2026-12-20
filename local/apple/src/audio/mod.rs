#[cfg(not(target_os = "macos"))]
mod absent;
#[cfg(target_os = "macos")]
mod queue;

#[cfg(not(target_os = "macos"))]
pub use absent::Speaker;
#[cfg(target_os = "macos")]
pub use queue::Speaker;
