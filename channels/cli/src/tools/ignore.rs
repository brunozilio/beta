use super::glob::Glob;
use sdk::ports::Files;

pub const FILE: &str = ".gitignore";

struct Rule {
    base: String,
    glob: Glob,
    negated: bool,
    folders_only: bool,
}

#[derive(Default)]
pub struct Ignore {
    rules: Vec<Rule>,
}

impl Ignore {
    pub fn load(&mut self, files: &dyn Files, folder: &str) {
        let base = folder.trim_end_matches('/');
        if let Ok(text) = files.read(&format!("{base}/{FILE}")) {
            self.rules
                .extend(text.lines().filter_map(|line| rule(base, line)));
        }
    }

    pub fn ignores(&self, path: &str, folder: bool) -> bool {
        let mut ignored = false;
        for rule in &self.rules {
            if rule.negated != ignored || (rule.folders_only && !folder) {
                continue;
            }
            let inside = path.strip_prefix(&rule.base);
            let Some(relative) = inside.and_then(|rest| rest.strip_prefix('/')) else {
                continue;
            };
            if rule.glob.matches(relative) {
                ignored = !rule.negated;
            }
        }
        ignored
    }
}

fn rule(base: &str, line: &str) -> Option<Rule> {
    let line = line.trim_end();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (negated, line) = match line.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let (folders_only, line) = match line.strip_suffix('/') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    if line.is_empty() {
        return None;
    }
    let glob = Glob::new(line).ok()?;
    Some(Rule {
        base: base.to_string(),
        glob,
        negated,
        folders_only,
    })
}

#[cfg(test)]
mod tests;
