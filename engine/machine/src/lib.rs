pub mod clock;
mod curl;
pub mod http;
pub mod log;
mod no_proxy;
pub mod random;

use std::path::Path;

pub fn private_folder(folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let failed = |error: std::io::Error| {
        format!(
            "could not prepare the private folder {}: {error}; check its permissions",
            folder.display()
        )
    };
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(failed)?;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).map_err(failed)
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests;
