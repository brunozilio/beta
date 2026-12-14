use sdk::ports::Files;

#[derive(Default)]
pub struct Git {
    pub branch: Option<String>,
    pub integration: Option<String>,
    pub origin: bool,
    pub hooks_path: Option<String>,
}

pub fn read(files: &dyn Files, path: &str) -> Git {
    let Some(folder) = folder(files, path) else {
        return Git::default();
    };
    let read = |name: &str| files.read(&format!("{folder}/{name}")).ok();
    let common = read("commondir")
        .map(|common| joined(&folder, common.trim()))
        .unwrap_or_else(|| folder.clone());
    let shared = |name: &str| files.read(&format!("{common}/{name}")).ok();
    let config = shared("config").unwrap_or_default();
    Git {
        branch: read("HEAD").and_then(|head| {
            head.trim()
                .strip_prefix("ref: refs/heads/")
                .map(str::to_string)
        }),
        integration: integration(&shared),
        origin: config.contains("[remote \"origin\"]"),
        hooks_path: hooks_path(&config),
    }
}

fn folder(files: &dyn Files, path: &str) -> Option<String> {
    let dot = format!("{path}/.git");
    if files.exists(&format!("{dot}/HEAD")) {
        return Some(dot);
    }
    let pointer = files.read(&dot).ok()?;
    let target = pointer.trim().strip_prefix("gitdir:")?.trim();
    Some(joined(path, target))
}

fn joined(base: &str, target: &str) -> String {
    match target.starts_with('/') {
        true => target.to_string(),
        false => format!("{base}/{target}"),
    }
}

fn integration(shared: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if let Some(head) = shared("refs/remotes/origin/HEAD") {
        return head
            .trim()
            .strip_prefix("ref: refs/remotes/")
            .map(str::to_string);
    }
    let packed = shared("packed-refs").unwrap_or_default();
    ["main", "master", "develop"]
        .iter()
        .find(|branch| {
            shared(&format!("refs/remotes/origin/{branch}")).is_some()
                || packed.contains(&format!("refs/remotes/origin/{branch}\n"))
        })
        .map(|branch| format!("origin/{branch}"))
}

fn hooks_path(config: &str) -> Option<String> {
    let mut core = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            core = line.eq_ignore_ascii_case("[core]");
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if core && key.trim().eq_ignore_ascii_case("hookspath") {
            return Some(value.trim().to_string());
        }
    }
    None
}
