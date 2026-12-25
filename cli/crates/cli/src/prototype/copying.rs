use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use toolbox::worktree::plain;
use worker::laying::tracked;

const LARGEST: u64 = 300 * 1024 * 1024;

fn failed(name: &str, error: &std::io::Error) -> String {
    format!("cannot copy {name} to the prototype: {error}")
}

fn one(from: &Path, to: &Path, left: &mut u64) -> Result<(), String> {
    let name = from.to_string_lossy();
    let Ok(meta) = fs::symlink_metadata(from) else {
        return Ok(());
    };
    let kind = meta.file_type();
    if !kind.is_file() && !kind.is_symlink() {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|error| failed(&name, &error))?;
    }
    if kind.is_symlink() {
        let lands = fs::read_link(from).and_then(|lands| symlink(lands, to));
        return lands.map_err(|error| failed(&name, &error));
    }
    *left = left.checked_sub(meta.len()).ok_or_else(|| {
        format!(
            "the project has more than {} MB of files, too many for a prototype",
            LARGEST / 1024 / 1024
        )
    })?;
    fs::copy(from, to).map_err(|error| failed(&name, &error))?;
    Ok(())
}

pub fn copied(tree: &Path, into: &Path) -> Result<(), String> {
    let above = into.parent().unwrap_or(into);
    fs::create_dir_all(above).map_err(|error| failed("the project", &error))?;
    if !plain(above) {
        return Err(format!(
            "{} is reached through a link; remove it",
            above.display()
        ));
    }
    let made = fs::create_dir(into).map_err(|error| failed("the project", &error));
    let mut left = LARGEST;
    let done = made.and_then(|()| {
        let names = tracked(tree)?;
        let mut each = names.iter();
        each.try_for_each(|name| one(&tree.join(name), &into.join(name), &mut left))
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(into);
    }
    done
}

#[cfg(test)]
mod tests;
