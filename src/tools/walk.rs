use sdk::ports::{Entry, Files};

const SKIPPED: [&str; 3] = [".git", "target", "node_modules"];
const MAX_ENTRIES: usize = 20_000;

fn name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn walk(files: &dyn Files, folder: &str, depth: usize) -> Result<Vec<Entry>, String> {
    let mut found = Vec::new();
    let mut pending = vec![(folder.to_string(), 1)];
    while let Some((current, level)) = pending.pop() {
        let mut entries = files.list(&current)?;
        entries.retain(|entry| !SKIPPED.contains(&name(&entry.path)));
        for entry in entries {
            if entry.folder && level < depth {
                pending.push((entry.path.clone(), level + 1));
            }
            found.push(entry);
        }
        if found.len() > MAX_ENTRIES {
            return Err(format!(
                "more than {MAX_ENTRIES} entries under {folder}; pass a narrower folder"
            ));
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}
