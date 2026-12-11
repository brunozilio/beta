use sdk::{Attempt, Guardrail, Past};

pub struct Workspace;

const SCRATCH: [&str; 2] = ["/tmp", "/private/tmp"];

pub(crate) fn resolve(root: &str, path: &str) -> String {
    let joined = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{root}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }
    format!("/{}", parts.join("/"))
}

fn inside(root: &str, path: &str) -> bool {
    if path.starts_with('~') {
        return false;
    }
    let root = resolve(root, "");
    let path = resolve(&root, path);
    path == root || root == "/" || path.starts_with(&format!("{root}/"))
}

fn scratch(root: &str, path: &str) -> bool {
    if path.starts_with('~') {
        return false;
    }
    let path = resolve(root, path);
    SCRATCH
        .iter()
        .any(|folder| path == *folder || path.starts_with(&format!("{folder}/")))
}

impl Guardrail for Workspace {
    fn name(&self) -> &'static str {
        "workspace"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        match attempt.paths.iter().find(|path| {
            !inside(attempt.root, path)
                && !scratch(attempt.root, path)
                && !attempt.granted.contains(path)
        }) {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is outside the workspace {}; work on files inside it, or in /tmp for scratch files",
                attempt.root
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Workspace, resolve};
    use crate::hooks::guardrails::testing::attempt;
    use sdk::Guardrail;

    fn allowed(path: &str) -> bool {
        Workspace
            .check(&attempt("read", "{}", &[path]).get(), &[])
            .is_ok()
    }

    #[test]
    fn paths_inside_the_workspace_pass_however_they_are_written() {
        assert!(allowed("src/main.rs"));
        assert!(allowed("./src/../Cargo.toml"));
        assert!(allowed("/work/app/src/main.rs"));
        assert!(allowed("."));
    }

    #[test]
    fn paths_that_leave_the_workspace_are_blocked() {
        assert!(!allowed("../other/secret.txt"));
        assert!(!allowed("src/../../../etc/passwd"));
        assert!(!allowed("/etc/passwd"));
        assert!(!allowed("~/.ssh/id_rsa"));
        assert!(!allowed("/work/app-two/file"));
    }

    #[test]
    fn scratch_files_in_tmp_pass_and_tricks_around_it_stay_blocked() {
        assert!(allowed("/tmp/t/fuzz.py"));
        assert!(allowed("/private/tmp/build.log"));
        assert!(allowed("/tmp"));
        assert!(!allowed("/tmp/../etc/passwd"));
        assert!(!allowed("/tmpfiles/secret"));
        assert!(!allowed("/var/tmp-other/x"));
    }

    #[test]
    fn a_path_the_harness_grants_passes_and_its_neighbours_stay_blocked() {
        let own = "/home/me/.beta/sessions/1-a.context.json";
        let granted = |path: &str| {
            let held = attempt("write_file", "{}", &[path]).granting(&[own]);
            Workspace.check(&held.get(), &[]).is_ok()
        };
        assert!(granted(own));
        assert!(!granted("/home/me/.beta/sessions/2-b.context.json"));
        assert!(!granted("/home/me/.beta/config.json"));
    }

    #[test]
    fn resolving_never_climbs_above_the_top() {
        assert_eq!(resolve("/work", "../../../x"), "/x");
        assert_eq!(resolve("/work/", "a//b/./c"), "/work/a/b/c");
    }
}
