pub mod comments;
pub mod files;
pub mod machine;
pub mod manifests;
pub mod placement;

use std::path::{Path, PathBuf};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[cfg(test)]
mod tests;
