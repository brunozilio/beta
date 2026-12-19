use super::Reach;
use super::release::{Asset, CHECKSUMS};
use std::fs;
use std::path::Path;

const MOST_ENTRIES: usize = 16;
const LARGEST: &str = "524288000";

fn plain(name: &str) -> bool {
    let chars = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    chars && !name.is_empty() && !name.starts_with('.')
}

fn text(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("{} is not a path this program can name", path.display()))
}

pub fn downloaded(reach: &Reach, url: &str, to: &Path) -> Result<(), String> {
    let args = [
        "--fail",
        "--location",
        "--silent",
        "--show-error",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-filesize",
        LARGEST,
        "--output",
        text(to)?,
        url,
    ];
    let folder = to.parent().unwrap_or(Path::new("/"));
    (reach.run)("curl", &args, folder).map(|_| ())
}

pub fn verified(bytes: &[u8], name: &str, sums: &str) -> Result<(), String> {
    let listed = sums.lines().find_map(|line| {
        let (hex, file) = line.split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name).then(|| hex.trim().to_lowercase())
    });
    let listed = listed.ok_or_else(|| format!("{CHECKSUMS} of the release lists no {name}; the release is incomplete, ask its owner to publish it again"))?;
    let actual = encoding::sha256::sha256_hex(bytes);
    match listed == actual {
        true => Ok(()),
        false => Err(format!(
            "{name} does not match its checksum in {CHECKSUMS} ({actual} instead of {listed}); it was not installed"
        )),
    }
}

pub fn entries(listing: &str) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = Vec::new();
    for line in listing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if !plain(line) || names.iter().any(|name| name == line) {
            return Err(format!(
                "the archive holds {line}; a plugin's archive holds only plain files at its root, each once"
            ));
        }
        names.push(line.to_string());
    }
    if names.is_empty() || names.len() > MOST_ENTRIES {
        return Err(format!(
            "the archive holds {} files; a plugin's archive holds its plugin.toml and its program",
            names.len()
        ));
    }
    Ok(names)
}

fn regular(into: &Path, names: &[String]) -> Result<(), String> {
    let found =
        fs::read_dir(into).map_err(|error| format!("cannot read {}: {error}", into.display()))?;
    for entry in found.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        if !kind.file_type().is_file() || !names.contains(&name) {
            return Err(format!(
                "the archive unpacked {name}, which is not one of its plain files; it was not installed"
            ));
        }
    }
    Ok(())
}

pub fn unpacked(
    reach: &Reach,
    (archive, sums): (&Asset, &Asset),
    work: &Path,
    into: &Path,
) -> Result<(), String> {
    if !plain(&archive.name) {
        return Err(format!(
            "{} is not an archive name this program takes",
            archive.name
        ));
    }
    let file = work.join(&archive.name);
    downloaded(reach, &archive.url, &file)?;
    let listed = work.join(CHECKSUMS);
    downloaded(reach, &sums.url, &listed)?;
    let bytes =
        fs::read(&file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    let sums =
        fs::read_to_string(&listed).map_err(|error| format!("cannot read {CHECKSUMS}: {error}"))?;
    verified(&bytes, &archive.name, &sums)?;
    let names = entries(&(reach.run)("tar", &["-tzf", text(&file)?], work)?)?;
    fs::create_dir_all(into)
        .map_err(|error| format!("cannot create {}: {error}", into.display()))?;
    (reach.run)("tar", &["-xzf", text(&file)?, "-C", text(into)?], work)?;
    regular(into, &names)
}

#[cfg(test)]
mod tests;
