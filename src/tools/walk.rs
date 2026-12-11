use super::ignore::{self, Ignore};
use crate::hooks::guardrails::protected;
use sdk::ports::{Entry, Files};

const SKIPPED: [&str; 3] = [".git", "target", "node_modules"];
const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 20;
const SNIFFED_BYTES: usize = 8_000;

fn name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn workspace_files(files: &dyn Files, root: &str) -> Result<Vec<String>, String> {
    let inside = format!("{}/", root.trim_end_matches('/'));
    let entries = walk(files, root, root, MAX_DEPTH)?;
    Ok(entries
        .into_iter()
        .filter(|entry| !entry.folder)
        .filter_map(|entry| entry.path.strip_prefix(&inside).map(str::to_string))
        .collect())
}

pub fn looks_binary(text: &str) -> bool {
    text.bytes().take(SNIFFED_BYTES).any(|byte| byte == 0)
}

fn above(root: &str, folder: &str) -> Vec<String> {
    let root = root.trim_end_matches('/');
    let Some(rest) = folder
        .trim_end_matches('/')
        .strip_prefix(&format!("{root}/"))
    else {
        return Vec::new();
    };
    let mut current = root.to_string();
    let mut found = vec![current.clone()];
    let parts: Vec<&str> = rest.split('/').collect();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        current = format!("{current}/{part}");
        found.push(current.clone());
    }
    found
}

pub fn readable(
    files: &dyn Files,
    root: &str,
    folder: &str,
    depth: usize,
) -> Result<Vec<Entry>, String> {
    let entries = walk(files, root, folder, depth)?;
    let kept = entries.into_iter();
    Ok(kept
        .filter(|entry| !entry.folder && !protected(&entry.path))
        .collect())
}

pub fn walk(
    files: &dyn Files,
    root: &str,
    folder: &str,
    depth: usize,
) -> Result<Vec<Entry>, String> {
    let mut ignore = Ignore::default();
    for parent in above(root, folder) {
        ignore.load(files, &parent);
    }
    let mut found = Vec::new();
    let mut pending = vec![(folder.to_string(), 1)];
    while let Some((current, level)) = pending.pop() {
        let mut entries = files.list(&current)?;
        let home = sys::brand::folder();
        if entries
            .iter()
            .any(|entry| !entry.folder && name(&entry.path) == ignore::FILE)
        {
            ignore.load(files, &current);
        }
        entries.retain(|entry| {
            let named = name(&entry.path);
            !SKIPPED.contains(&named) && named != home && !ignore.ignores(&entry.path, entry.folder)
        });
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
            &sys::brand::fill("/work/{folder}/worktrees/ABC-1/src/main.rs"),
        ] {
            disk.write(path, "").unwrap();
        }
        let paths = |folder: &str| -> Vec<String> {
            let found = walk(&disk, "/work", folder, 9).unwrap();
            found.into_iter().map(|entry| entry.path).collect()
        };
        assert_eq!(paths("/work"), vec!["/work/src", "/work/src/main.rs"]);
        assert!(
            paths(&sys::brand::fill("/work/{folder}/worktrees/ABC-1")).contains(&sys::brand::fill(
                "/work/{folder}/worktrees/ABC-1/src/main.rs"
            ))
        );
    }

    #[test]
    fn the_files_to_read_leave_out_folders_and_files_that_hold_credentials() {
        let disk = Memory::default();
        for path in [
            "/work/src/main.rs",
            "/work/.env",
            "/work/.env.sample",
            "/work/deploy/server.key",
            "/work/.ssh/config",
        ] {
            disk.write(path, "").unwrap();
        }
        let found = readable(&disk, "/work", "/work", 9).unwrap();
        let paths: Vec<String> = found.into_iter().map(|entry| entry.path).collect();
        assert_eq!(paths, vec!["/work/.env.sample", "/work/src/main.rs"]);
    }

    fn paths_under(disk: &Memory, folder: &str) -> Vec<String> {
        let found = walk(disk, "/work", folder, 9).unwrap();
        found.into_iter().map(|entry| entry.path).collect()
    }

    #[test]
    fn the_gitignore_files_hide_what_they_name_and_nested_ones_add_rules() {
        let disk = Memory::default();
        for (path, text) in [
            ("/work/.gitignore", "build/\n*.log\n"),
            ("/work/app/.gitignore", "generated\n"),
            ("/work/app/Main.java", ""),
            ("/work/app/build/Main.class", ""),
            ("/work/app/generated/Api.java", ""),
            ("/work/app/run.log", ""),
            ("/work/web/generated/api.ts", ""),
        ] {
            disk.write(path, text).unwrap();
        }
        assert_eq!(
            paths_under(&disk, "/work"),
            vec![
                "/work/.gitignore",
                "/work/app",
                "/work/app/.gitignore",
                "/work/app/Main.java",
                "/work/web",
                "/work/web/generated",
                "/work/web/generated/api.ts",
            ]
        );
    }

    #[test]
    fn a_search_inside_a_subfolder_still_follows_the_rules_above_it() {
        let disk = Memory::default();
        for (path, text) in [
            ("/work/.gitignore", "*.class\n"),
            ("/work/app/src/A.java", ""),
            ("/work/app/src/A.class", ""),
        ] {
            disk.write(path, text).unwrap();
        }
        assert_eq!(
            paths_under(&disk, "/work/app/src"),
            vec!["/work/app/src/A.java"]
        );
    }

    #[test]
    fn a_file_with_a_nul_byte_looks_binary() {
        assert!(looks_binary("PK\u{3}\u{4}\0\0"));
        assert!(!looks_binary("plain text\n"));
    }
}
