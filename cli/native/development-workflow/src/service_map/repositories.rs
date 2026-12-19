use super::{NOT_REPOSITORIES, TEST_ENDINGS, TEST_FOLDERS};
use sdk::ports::Files;

pub fn name(root: &str, path: &str) -> String {
    let root = root.trim_end_matches('/');
    match path.strip_prefix(&format!("{root}/")) {
        Some(inside) => inside.to_string(),
        None => path.rsplit('/').next().unwrap_or(path).to_string(),
    }
}

fn subfolders(files: &dyn Files, folder: &str) -> Vec<String> {
    let entries = files.list(folder).unwrap_or_default();
    entries
        .into_iter()
        .filter(|entry| entry.folder)
        .filter(|entry| {
            let named = entry.path.rsplit('/').next().unwrap_or_default();
            !named.starts_with('.') && !NOT_REPOSITORIES.contains(&named)
        })
        .map(|entry| entry.path)
        .collect()
}

pub fn repositories(files: &dyn Files, folder: &str) -> Vec<String> {
    let folder = folder.trim_end_matches('/');
    let repository = |path: &str| files.exists(&format!("{path}/.git"));
    let mut found = Vec::new();
    if repository(folder) {
        found.push(folder.to_string());
    }
    for child in subfolders(files, folder) {
        if repository(&child) {
            found.push(child);
            continue;
        }
        found.extend(
            subfolders(files, &child)
                .into_iter()
                .filter(|grand| repository(grand)),
        );
    }
    if found.is_empty() {
        found.push(folder.to_string());
    }
    found.sort();
    found
}

pub fn hidden(inside: &str) -> bool {
    inside.split('/').any(|part| part.starts_with('.'))
}

pub fn tested(path: &str) -> bool {
    let named = path.rsplit('/').next().unwrap_or(path);
    path.split('/').any(|part| TEST_FOLDERS.contains(&part))
        || TEST_ENDINGS.iter().any(|end| named.ends_with(end))
        || (named.starts_with("test_") && named.ends_with(".py"))
        || (named.ends_with("Test.java")
            || named.ends_with("Tests.java")
            || named.ends_with("Test.cs"))
}

pub fn configuration(path: &str) -> bool {
    let named = path.rsplit('/').next().unwrap_or(path);
    let endings = [
        ".yml",
        ".yaml",
        ".properties",
        ".env.example",
        ".env.sample",
        ".env.template",
    ];
    endings.iter().any(|end| named.ends_with(end))
        || (named.starts_with("appsettings") && named.ends_with(".json"))
}
