use super::Reach;
use super::source::Source;
use plugin::manifest::{self, FILE, Manifest};
use std::fs;
use std::path::Path;

fn folder(source: &Source) -> String {
    match source {
        Source::Github { owner, repo, .. } => format!("{owner}-{repo}"),
        Source::Git { url, .. } => {
            let digest = encoding::sha256::sha256_hex(url.as_bytes());
            format!("git-{}", digest.get(..16).unwrap_or(&digest))
        }
    }
}

fn text(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("{} is not a path this program can name", path.display()))
}

fn cargo(reach: &Reach, home: &Path) -> Result<(), String> {
    let platform = super::release::platform().unwrap_or("this platform");
    (reach.run)("cargo", &["--version"], home)
        .map(|_| ())
        .map_err(|_| {
            format!(
                "the release has no build for {platform}, so the plugin must be compiled here, and cargo is not installed: install Rust from https://rustup.rs and try again, or ask the plugin's owner to attach a build for {platform} to its release"
            )
        })
}

fn wanted(source: &Source, clone: &Path) -> Result<(String, String), String> {
    if let Some(plugin) = source.plugin() {
        return Ok((plugin.to_string(), format!("plugin-{plugin}")));
    }
    let described = fs::read_to_string(clone.join(FILE)).map_err(|_| {
        format!(
            "{0} holds no {FILE} at its root; if it holds several plugins, name one as {0}/<plugin>",
            source.untagged().shown()
        )
    })?;
    Ok((manifest::read(&described)?.name, "compile".to_string()))
}

pub fn built(
    reach: &Reach,
    source: &Source,
    tag: Option<&str>,
    home: &Path,
) -> Result<Manifest, String> {
    cargo(reach, home)?;
    let cache = home.join("cache").join("plugins");
    fs::create_dir_all(&cache)
        .map_err(|error| format!("cannot create {}: {error}", cache.display()))?;
    let clone = cache.join(folder(source));
    if clone.exists() {
        fs::remove_dir_all(&clone)
            .map_err(|error| format!("cannot clear {}: {error}", clone.display()))?;
    }
    let url = source.url();
    let mut args = vec!["clone", "--depth", "1"];
    if let Some(tag) = tag {
        args.extend(["--branch", tag]);
    }
    args.extend(["--", url.as_str(), text(&clone)?]);
    (reach.run)("git", &args, &cache)?;
    let (name, goal) = wanted(source, &clone)?;
    let plugins = home.join("plugins");
    let target = format!("PLUGINS={}", text(&plugins)?);
    (reach.run)("make", &[&goal, &target], &clone)?;
    let installed = plugins.join(&name).join(FILE);
    let installed = fs::read_to_string(&installed)
        .map_err(|_| format!("make {goal} in {} installed no {FILE}; build it there and run /plugins install <folder>", clone.display()))?;
    manifest::read(&installed)
}

#[cfg(test)]
mod tests;
