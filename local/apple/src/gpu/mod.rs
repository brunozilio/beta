#[cfg(not(target_os = "macos"))]
mod absent;
#[cfg(target_os = "macos")]
mod metal;

#[cfg(not(target_os = "macos"))]
pub use absent::{Buffer, Gpu, Library, Pass};
#[cfg(target_os = "macos")]
pub use metal::{Buffer, Gpu, Library, Pass};

#[derive(Clone, Copy)]
pub struct Work<'a> {
    pub kernel: &'a str,
    pub groups: [usize; 2],
    pub threads: [usize; 2],
}

#[cfg(all(test, target_os = "macos"))]
mod tests;
