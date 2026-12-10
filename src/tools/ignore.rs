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
mod tests {
    use super::*;
    use testkit::Memory;

    fn rules(pairs: &[(&str, &str)]) -> Ignore {
        let disk = Memory::default();
        let mut ignore = Ignore::default();
        for (folder, text) in pairs {
            disk.write(&format!("{folder}/{FILE}"), text).unwrap();
            ignore.load(&disk, folder);
        }
        ignore
    }

    #[test]
    fn names_and_globs_are_ignored_at_any_depth() {
        let ignore = rules(&[("/work", "*.class\n.gradle\n")]);
        assert!(ignore.ignores("/work/a/B.class", false));
        assert!(ignore.ignores("/work/sub/.gradle", true));
        assert!(!ignore.ignores("/work/B.java", false));
    }

    #[test]
    fn comments_and_blank_lines_are_skipped() {
        let ignore = rules(&[("/work", "# build output\n\n   \n")]);
        assert!(!ignore.ignores("/work/# build output", false));
    }

    #[test]
    fn a_trailing_slash_ignores_only_folders() {
        let ignore = rules(&[("/work", "build/\n")]);
        assert!(ignore.ignores("/work/build", true));
        assert!(ignore.ignores("/work/module/build", true));
        assert!(!ignore.ignores("/work/build", false));
    }

    #[test]
    fn a_leading_slash_holds_the_rule_to_its_own_folder() {
        let ignore = rules(&[("/work", "/dist\n")]);
        assert!(ignore.ignores("/work/dist", true));
        assert!(!ignore.ignores("/work/web/dist", true));
    }

    #[test]
    fn a_negation_brings_a_file_back_and_the_last_rule_wins() {
        let ignore = rules(&[("/work", "*.json\n!package.json\n")]);
        assert!(ignore.ignores("/work/data.json", false));
        assert!(!ignore.ignores("/work/package.json", false));
        let ignore = rules(&[("/work", "!keep.log\n*.log\n")]);
        assert!(ignore.ignores("/work/keep.log", false));
    }

    #[test]
    fn a_nested_file_applies_only_below_its_folder_and_overrides_the_parent() {
        let ignore = rules(&[
            ("/work", "*.gen.ts\n"),
            ("/work/web", "generated/\n!keep.gen.ts\n"),
        ]);
        assert!(ignore.ignores("/work/web/generated", true));
        assert!(!ignore.ignores("/work/api/generated", true));
        assert!(!ignore.ignores("/work/web/keep.gen.ts", false));
        assert!(ignore.ignores("/work/api/keep.gen.ts", false));
    }

    #[test]
    fn a_missing_file_ignores_nothing() {
        let mut ignore = Ignore::default();
        ignore.load(&Memory::default(), "/work");
        assert!(!ignore.ignores("/work/anything", false));
    }
}
