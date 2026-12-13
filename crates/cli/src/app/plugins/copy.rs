use std::fs;
use std::path::Path;

pub fn copied(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|error| format!("cannot create {}: {error}", to.display()))?;
    let entries =
        fs::read_dir(from).map_err(|error| format!("cannot read {}: {error}", from.display()))?;
    for entry in entries.flatten() {
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_file() {
            fs::copy(entry.path(), to.join(entry.file_name()))
                .map_err(|error| format!("cannot copy {}: {error}", entry.path().display()))?;
        }
    }
    Ok(())
}

pub fn replaced(staged: &Path, target: &Path) -> Result<(), String> {
    if target.exists() {
        fs::remove_dir_all(target)
            .map_err(|error| format!("cannot replace {}: {error}", target.display()))?;
    }
    fs::rename(staged, target)
        .map_err(|error| format!("cannot install into {}: {error}", target.display()))
}
