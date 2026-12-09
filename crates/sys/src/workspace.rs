use std::fs;
use std::path::{Component, Path, PathBuf};

pub fn resolve_in_workspace(root: &Path, requested: &str) -> Result<PathBuf, String> {
    let normalized = normalize(&root.join(requested));
    let target = fs::canonicalize(&normalized).unwrap_or(normalized);
    if target.starts_with(root) {
        Ok(target)
    } else {
        Err(format!(
            "{requested} is outside the workspace; use a path inside it"
        ))
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::resolve_in_workspace;
    use std::fs;

    #[test]
    fn keeps_paths_inside_and_blocks_escapes() {
        let root = std::env::temp_dir().join(format!("harness-ws-{}", std::process::id()));
        fs::create_dir_all(root.join("sub")).unwrap();
        let root = fs::canonicalize(&root).unwrap();
        assert!(resolve_in_workspace(&root, "sub/new.txt").is_ok());
        assert!(resolve_in_workspace(&root, "../escape.txt").is_err());
        assert!(resolve_in_workspace(&root, "/etc/passwd").is_err());
    }
}
