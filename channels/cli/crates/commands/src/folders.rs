use crate::Host;

fn named(home: &str, root: &str, given: &str) -> Result<String, String> {
    let given = given.trim().trim_matches(['\'', '"']);
    if given.is_empty() {
        return Err("name the folder to add: /add-dir <folder>".to_string());
    }
    let home = home.trim_end_matches('/');
    let path = match given.strip_prefix('~') {
        None if given.starts_with('/') => given.to_string(),
        None => format!("{}/{given}", root.trim_end_matches('/')),
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("{home}{rest}")
        }
        Some(_) => {
            return Err(format!(
                "{given} is not a folder this program can find; name it by its absolute path"
            ));
        }
    };
    Ok(path)
}

fn within(folder: &str, path: &str) -> bool {
    path == folder || folder == "/" || path.starts_with(&format!("{folder}/"))
}

pub fn checked(host: &Host, added: &[String], given: &str) -> Result<String, String> {
    let files = host.lent.files;
    let home = host.env.var("HOME").unwrap_or_default();
    let path = named(&home, &host.root, given)?;
    let folder = files.real(&path);
    if files.list(&folder).is_err() {
        return Err(format!(
            "{folder} is not a folder; name a folder that exists"
        ));
    }
    let root = files.real(&host.root);
    if within(&root, &folder) {
        return Err(format!("{folder} is already inside the workspace {root}"));
    }
    if added.iter().any(|added| within(added, &folder)) {
        return Err(format!("{folder} is already part of the workspace"));
    }
    Ok(folder)
}

pub fn existing(files: &dyn sdk::ports::Files, folders: Vec<String>) -> Vec<String> {
    let found = |folder: &String| files.list(folder).is_ok();
    folders.into_iter().filter(found).collect()
}

#[cfg(test)]
mod tests;
