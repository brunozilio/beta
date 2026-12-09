use sdk::ports::{Entry, Files};

const SKIPPED: [&str; 4] = [".git", ".beta", "target", "node_modules"];
const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 20;

fn name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn workspace_files(files: &dyn Files, root: &str) -> Result<Vec<String>, String> {
    let inside = format!("{}/", root.trim_end_matches('/'));
    let entries = walk(files, root, MAX_DEPTH)?;
    Ok(entries
        .into_iter()
        .filter(|entry| !entry.folder)
        .filter_map(|entry| entry.path.strip_prefix(&inside).map(str::to_string))
        .collect())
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

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::Memory;

    #[test]
    fn workspace_files_are_listed_relative_to_the_root() {
        let disk = Memory::default();
        for path in ["/work/README.md", "/elsewhere/x.rs"] {
            disk.write(path, "").unwrap();
        }
        assert_eq!(workspace_files(&disk, "/work").unwrap(), vec!["README.md"]);
    }

    #[test]
    fn a_search_from_the_checkout_skips_the_worktrees_and_one_from_inside_sees_them() {
        let disk = Memory::default();
        for path in [
            "/work/src/main.rs",
            "/work/.beta/worktrees/ABC-1/src/main.rs",
        ] {
            disk.write(path, "").unwrap();
        }
        let paths = |folder: &str| -> Vec<String> {
            let found = walk(&disk, folder, 9).unwrap();
            found.into_iter().map(|entry| entry.path).collect()
        };
        assert_eq!(paths("/work"), vec!["/work/src", "/work/src/main.rs"]);
        assert!(
            paths("/work/.beta/worktrees/ABC-1")
                .contains(&"/work/.beta/worktrees/ABC-1/src/main.rs".to_string())
        );
    }
}
