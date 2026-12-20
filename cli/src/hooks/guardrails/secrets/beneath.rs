use super::reads::Beneath;
use sdk::ports::Files;

const SKIPPED: [&str; 3] = [".git", "target", "node_modules"];
const MOST: usize = 20_000;
const DEEPEST: usize = 20;

fn name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn found(
    files: &dyn Files,
    beneath: &Beneath,
    secret: &dyn Fn(&str) -> bool,
) -> Result<Option<String>, String> {
    let mut pending = vec![(beneath.folder.clone(), files.real(&beneath.folder), 1)];
    let mut seen = 0;
    while let Some((folder, real, level)) = pending.pop() {
        let Ok(entries) = files.list(&folder) else {
            continue;
        };
        for entry in entries {
            let named = name(&entry.path);
            if !beneath.hidden && named.starts_with('.') {
                continue;
            }
            if secret(&entry.path) {
                return Ok(Some(entry.path));
            }
            let inner = format!("{}/{named}", real.trim_end_matches('/'));
            let unlinked = files.real(&entry.path) == inner;
            if entry.folder && level < DEEPEST && unlinked && !SKIPPED.contains(&named) {
                pending.push((entry.path, inner, level + 1));
            }
            seen += 1;
        }
        if seen > MOST {
            return Err(format!(
                "this command reads every file under {}, more than {MOST}, and some may hold credentials; name narrower folders",
                beneath.folder
            ));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
