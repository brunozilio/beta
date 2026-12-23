mod archive;
mod built;
mod machine;
pub(crate) mod release;
mod source;

use plugin::manifest::{self, FILE, Manifest};
use sdk::ports::Http;
use source::Source;
use std::fs;
use std::path::{Path, PathBuf};

pub use machine::ran;
pub use source::parse;

pub const SOURCE: &str = "source";

pub type Run<'a> = &'a dyn Fn(&str, &[&str], &Path) -> Result<String, String>;

pub struct Reach<'a> {
    pub http: &'a dyn Http,
    pub run: Run<'a>,
}

fn shelf(home: &str) -> PathBuf {
    Path::new(home).join(super::FOLDER)
}

fn kept(folder: &Path, source: &Source) -> Result<(), String> {
    fs::write(folder.join(SOURCE), format!("{}\n", source.shown()))
        .map_err(|error| format!("cannot write {}: {error}", folder.display()))
}

fn executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("cannot make {} runnable: {error}", path.display()))
}

fn prebuilt(
    reach: &Reach,
    home: &str,
    assets: (&release::Asset, &release::Asset),
    source: &Source,
) -> Result<Manifest, String> {
    let plugins = shelf(home);
    let staging = plugins.join(format!(".fetching-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    let (work, into) = (staging.join("download"), staging.join("plugin"));
    fs::create_dir_all(&work)
        .map_err(|error| format!("cannot create {}: {error}", work.display()))?;
    let installed = archive::unpacked(reach, assets, &work, &into).and_then(|()| {
        let manifest = manifest::read(
            &fs::read_to_string(into.join(FILE))
                .map_err(|_| format!("the archive holds no {FILE}"))?,
        )?;
        source.offers(&manifest.name)?;
        let program = into.join(&manifest.command);
        if !program.is_file() {
            return Err(format!(
                "the archive holds no {}, the program its {FILE} names",
                manifest.command
            ));
        }
        executable(&program)?;
        kept(&into, source)?;
        super::copy::replaced(&into, &plugins.join(&manifest.name))?;
        Ok(manifest)
    });
    let _ = fs::remove_dir_all(&staging);
    installed
}

fn tagged(source: &Source, tag: &str) -> Source {
    match source {
        Source::Github {
            owner,
            repo,
            plugin,
            ..
        } => Source::Github {
            owner: owner.clone(),
            repo: repo.clone(),
            plugin: plugin.clone(),
            tag: Some(tag.to_string()),
        },
        other => other.clone(),
    }
}

fn fetched(reach: &Reach, home: &str, source: &Source) -> Result<Manifest, String> {
    let mut tag = source.tag().map(str::to_string);
    if let Source::Github { owner, repo, .. } = source
        && let Some(found) = release::found(reach.http, (owner, repo), tag.as_deref())?
    {
        let pinned = tagged(source, &found.tag);
        let platform = release::platform().unwrap_or_default();
        if let Some(assets) = release::chosen(&found, source.plugin(), platform) {
            return prebuilt(reach, home, assets, &pinned);
        }
        tag = Some(found.tag.clone());
    }
    let pinned = match &tag {
        Some(tag) => tagged(source, tag),
        None => source.clone(),
    };
    let manifest = built::built(reach, source, tag.as_deref(), Path::new(home))?;
    kept(&shelf(home).join(&manifest.name), &pinned)?;
    Ok(manifest)
}

pub fn install(reach: &Reach, home: &str, spec: &str) -> Result<Manifest, String> {
    fetched(reach, home, &parse(spec)?)
}

pub fn origin(home: &str, name: &str) -> Result<String, String> {
    let folder = shelf(home).join(name);
    if !folder.join(FILE).is_file() {
        return Err(format!(
            "no plugin named {name} is installed; /plugins lists them"
        ));
    }
    let kept = fs::read_to_string(folder.join(SOURCE)).map_err(|_| {
        format!("{name} was installed from a folder, so there is nothing to update it from; install it again from its folder or its repository")
    })?;
    Ok(kept.trim().to_string())
}

pub fn update(reach: &Reach, home: &str, name: &str) -> Result<Manifest, String> {
    let source = parse(&origin(home, name)?)?.untagged();
    let manifest = fetched(reach, home, &source)?;
    match manifest.name == name {
        true => Ok(manifest),
        false => Err(format!(
            "{} now offers the plugin {} instead of {name}; both are installed, remove the one you do not want",
            source.shown(),
            manifest.name
        )),
    }
}

#[cfg(test)]
mod tests;
