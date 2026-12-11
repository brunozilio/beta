use crate::tools::glob::Glob;
use json::Value;

const KEY: &str = "worktree_exceptions";

pub struct Exception {
    folder: String,
    glob: Glob,
}

impl Exception {
    pub fn covers(&self, path: &str) -> bool {
        let inside = path
            .strip_prefix(&self.folder)
            .and_then(|rest| rest.strip_prefix('/'));
        inside.is_some_and(|relative| !git(relative) && self.glob.matches(relative))
    }
}

fn git(relative: &str) -> bool {
    relative == ".git" || relative.starts_with(".git/") || relative.contains("/.git/")
}

fn placed(entry: &Value) -> Option<Exception> {
    let folder = entry.get("folder").and_then(Value::as_str)?;
    let pattern = entry.get("pattern").and_then(Value::as_str)?.trim();
    if pattern.is_empty() {
        return None;
    }
    Some(Exception {
        folder: folder.trim_end_matches('/').to_string(),
        glob: Glob::new(pattern).ok()?,
    })
}

pub fn team(config: &Value) -> Vec<Exception> {
    let listed = config.get(KEY).and_then(Value::as_array);
    listed
        .unwrap_or_default()
        .iter()
        .filter_map(placed)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::team;

    fn covered(entries: &str, path: &str) -> bool {
        let config = json::parse(&format!(r#"{{"worktree_exceptions":{entries}}}"#)).unwrap();
        team(&config).iter().any(|each| each.covers(path))
    }

    #[test]
    fn a_repository_glob_holds_only_in_its_own_repository() {
        let pay = r#"[{"folder":"/work/app/services/pay","pattern":"docs/**"},{"folder":"/work/app","pattern":"test.txt"}]"#;
        assert!(covered(pay, "/work/app/services/pay/docs/api.md"));
        assert!(!covered(pay, "/work/app/docs/api.md"));
        assert!(covered(pay, "/work/app/test.txt"));
        assert!(covered(pay, "/work/app/src/test.txt"));
        assert!(!covered(pay, "/work/app/src/main.rs"));
        assert!(!covered(pay, "/elsewhere/test.txt"));
    }

    #[test]
    fn git_internals_are_never_an_exception() {
        let all = r#"[{"folder":"/work/app","pattern":"**"}]"#;
        assert!(covered(all, "/work/app/README.md"));
        assert!(!covered(all, "/work/app/.git/config"));
        assert!(!covered(all, "/work/app/.git"));
        assert!(!covered(
            all,
            "/work/app/services/pay/.git/hooks/pre-commit"
        ));
    }

    #[test]
    fn a_plain_text_a_broken_or_an_empty_pattern_is_never_kept() {
        let broken = r#"["src/a",{"folder":"/work/app","pattern":"src/{a"},{"folder":"/work/app","pattern":" "}]"#;
        assert!(!covered(broken, "/work/app/src/a"));
    }
}
