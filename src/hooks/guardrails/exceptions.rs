use crate::tools::glob::Glob;
use json::Value;

pub const KEY: &str = "worktree_exceptions";

pub struct Exception {
    folder: Option<String>,
    glob: Glob,
}

impl Exception {
    fn matches(&self, folder: &str, path: &str) -> bool {
        let inside = path
            .strip_prefix(folder)
            .and_then(|rest| rest.strip_prefix('/'));
        inside.is_some_and(|relative| !git(relative) && self.glob.matches(relative))
    }

    pub fn covers(&self, checkouts: &[String], path: &str) -> bool {
        match &self.folder {
            Some(folder) => self.matches(folder, path),
            None => checkouts.iter().any(|each| self.matches(each, path)),
        }
    }
}

fn git(relative: &str) -> bool {
    relative == ".git" || relative.starts_with(".git/") || relative.contains("/.git/")
}

pub fn pattern(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(
            "give a path or a glob relative to the repository, such as notes.md or docs/**"
                .to_string(),
        );
    }
    Glob::new(text).map(|_| text.to_string())
}

fn entries(config: &Value) -> &[Value] {
    let listed = config.get(KEY).and_then(Value::as_array);
    listed.unwrap_or_default()
}

fn listed(config: &Value) -> Vec<String> {
    let texts = entries(config).iter().filter_map(Value::as_str);
    texts.map(str::to_string).collect()
}

fn own(text: &str) -> Option<Exception> {
    let glob = Glob::new(pattern(text).ok()?.as_str()).ok()?;
    Some(Exception { folder: None, glob })
}

fn placed(entry: &Value) -> Option<Exception> {
    let folder = entry.get("folder").and_then(Value::as_str)?;
    let mut exception = own(entry.get("pattern").and_then(Value::as_str)?)?;
    exception.folder = Some(folder.trim_end_matches('/').to_string());
    Some(exception)
}

pub fn personal(config: &Value) -> Vec<Exception> {
    listed(config).iter().filter_map(|text| own(text)).collect()
}

pub fn team(config: &Value) -> Vec<Exception> {
    entries(config).iter().filter_map(placed).collect()
}

#[cfg(test)]
mod tests {
    use super::{pattern, personal, team};

    fn config(text: &str) -> json::Value {
        json::parse(text).unwrap()
    }

    const CHECKOUTS: [&str; 2] = ["/work/app", "/work/app/services/pay"];

    fn covered(text: &str, path: &str) -> bool {
        let checkouts = CHECKOUTS.map(str::to_string);
        let parsed = config(text);
        let all = personal(&parsed).into_iter().chain(team(&parsed));
        all.into_iter().any(|each| each.covers(&checkouts, path))
    }

    #[test]
    fn a_personal_glob_holds_in_every_checkout_relative_to_it() {
        let own = r#"{"worktree_exceptions":["test.txt","docs/**"]}"#;
        assert!(covered(own, "/work/app/test.txt"));
        assert!(covered(own, "/work/app/src/test.txt"));
        assert!(covered(own, "/work/app/docs/guide/intro.md"));
        assert!(covered(own, "/work/app/services/pay/docs/api.md"));
        assert!(!covered(own, "/work/app/src/main.rs"));
        assert!(!covered(own, "/elsewhere/test.txt"));
    }

    #[test]
    fn a_repository_glob_holds_only_in_its_own_repository() {
        let team =
            r#"{"worktree_exceptions":[{"folder":"/work/app/services/pay","pattern":"notes.md"}]}"#;
        assert!(covered(team, "/work/app/services/pay/notes.md"));
        assert!(!covered(team, "/work/app/notes.md"));
    }

    #[test]
    fn git_internals_are_never_an_exception() {
        let all = r#"{"worktree_exceptions":["**"]}"#;
        assert!(covered(all, "/work/app/README.md"));
        assert!(!covered(all, "/work/app/.git/config"));
        assert!(!covered(all, "/work/app/.git"));
        assert!(!covered(
            all,
            "/work/app/services/pay/.git/hooks/pre-commit"
        ));
    }

    #[test]
    fn a_broken_or_empty_pattern_is_refused_and_never_kept() {
        assert!(pattern("  ").is_err());
        assert!(pattern("src/{a").is_err());
        assert_eq!(pattern(" docs/** "), Ok("docs/**".to_string()));
        assert!(!covered(
            r#"{"worktree_exceptions":["src/{a", ""]}"#,
            "/work/app/src/a"
        ));
    }
}
