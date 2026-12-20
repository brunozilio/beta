use crate::machine::Programs;
use crate::owners::Owner;
use crate::store::private_folder;
use crate::value::{holds, object, string, text};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const FOLDER: &str = "repos";
const PAGES: usize = 3;
const FULL: usize = 100;
const ASKED: &str = "sort=pushed&per_page=100&affiliation=owner,collaborator,organization_member";

pub fn shelf(home: &Path, owner: &Owner) -> PathBuf {
    let whose = owner.folder(home);
    let name = match owner.manages {
        true => "server".into(),
        false => whose.file_name().unwrap_or_default().to_os_string(),
    };
    home.join(FOLDER).join(name)
}

pub fn managed(home: &Path, repo: &str) -> bool {
    holds_in(&home.join(FOLDER), repo)
}

pub fn holds_in(shelf: &Path, path: &str) -> bool {
    let real = |path: &Path| path.canonicalize().ok();
    match (real(shelf), real(Path::new(path))) {
        (Some(shelf), Some(path)) => path.starts_with(shelf),
        _ => false,
    }
}

pub fn named(given: &str) -> Result<(&str, &str), String> {
    let plain = |part: &str| {
        let fits = |each: u8| each.is_ascii_alphanumeric() || b"._-".contains(&each);
        !part.is_empty()
            && part.len() <= 100
            && part.bytes().all(fits)
            && !part.starts_with(['.', '-'])
    };
    let found = given.split_once('/');
    found
        .filter(|(owner, name)| plain(owner) && plain(name))
        .ok_or_else(|| "name the repository as owner/name".to_string())
}

pub fn listed(programs: &Programs) -> Result<Value, String> {
    let mut all = Vec::new();
    for page in 1..=PAGES {
        let path = format!("user/repos?{ASKED}&page={page}");
        let ran = programs.run(&["gh", "api", &path], Path::new("/"));
        let read = json::parse(&ran.out).ok().filter(|_| ran.ok);
        let Some(Value::Array(found)) = read else {
            return Err(format!(
                "GitHub did not list the repositories: {}",
                ran.err.trim()
            ));
        };
        let last = found.len() < FULL;
        all.extend(found.iter().map(|repo| {
            object(vec![
                ("name", string(text(repo, "full_name"))),
                ("private", Value::Bool(holds(repo.get("private")))),
            ])
        }));
        if last {
            break;
        }
    }
    Ok(Value::Array(all))
}

pub fn clone(programs: &Programs, shelf: &Path, given: &str) -> Result<PathBuf, String> {
    let (owner, name) = named(given)?;
    let at = shelf.join(owner).join(name);
    if at.join(".git").exists() {
        return Ok(at);
    }
    private_folder(&shelf.join(owner))?;
    let draft = shelf.join(owner).join(format!(".{name}.new"));
    let _ = fs::remove_dir_all(&draft);
    let url = format!("https://github.com/{owner}/{name}.git");
    let line = [
        "git",
        "clone",
        "--quiet",
        "--",
        &url,
        &draft.to_string_lossy(),
    ];
    let ran = programs.run(&line, Path::new("/"));
    if !ran.ok {
        let _ = fs::remove_dir_all(&draft);
        return Err(format!("cannot clone {given}: {}", ran.err.trim()));
    }
    fs::rename(&draft, &at).map_err(|error| format!("cannot keep {given}: {error}"))?;
    Ok(at)
}
