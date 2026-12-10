use regex::{Regex, escape};

#[derive(Debug, Clone)]
pub struct Glob(Regex);

impl Glob {
    pub fn new(pattern: &str) -> Result<Glob, String> {
        let anchored = pattern.trim_end_matches('/').contains('/');
        let body = translate(pattern.strip_prefix('/').unwrap_or(pattern));
        let prefix = if anchored { "" } else { "(.*/)?" };
        Regex::new(&format!("^{prefix}{body}$"), false)
            .map(Glob)
            .map_err(|problem| format!("{pattern:?} is not a valid glob: {problem}"))
    }

    pub fn matches(&self, relative: &str) -> bool {
        self.0.is_match(relative)
    }
}

fn translate(glob: &str) -> String {
    let chars: Vec<char> = glob.chars().collect();
    let mut out = String::new();
    let mut braces = 0usize;
    let mut at = 0;
    while at < chars.len() {
        let rest = &chars[at..];
        let after_slash = at == 0 || chars[at - 1] == '/';
        let (piece, used) = match rest {
            ['*', '*', '/', ..] if after_slash => ("(.*/)?".to_string(), 3),
            ['*', '*'] if after_slash => (".*".to_string(), 2),
            ['*', '*', ..] => ("[^/]*".to_string(), 2),
            ['*', ..] => ("[^/]*".to_string(), 1),
            ['?', ..] => ("[^/]".to_string(), 1),
            ['[', ..] => class(rest),
            ['\\', c, ..] => (escape(&c.to_string()), 2),
            ['{', ..] => {
                braces += 1;
                ("(".to_string(), 1)
            }
            [',', ..] if braces > 0 => ("|".to_string(), 1),
            ['}', ..] if braces > 0 => {
                braces -= 1;
                (")".to_string(), 1)
            }
            [c, ..] => (escape(&c.to_string()), 1),
            [] => break,
        };
        out.push_str(&piece);
        at += used;
    }
    out
}

fn class(rest: &[char]) -> (String, usize) {
    let mut inside = 1;
    if matches!(rest.get(inside), Some('!' | '^')) {
        inside += 1;
    }
    if rest.get(inside) == Some(&']') {
        inside += 1;
    }
    let Some(close) = (inside..rest.len()).find(|at| rest[*at] == ']') else {
        return ("\\[".to_string(), 1);
    };
    let mut out = String::from("[");
    for (offset, c) in rest[1..close].iter().enumerate() {
        match (offset, c) {
            (0, '!') => out.push('^'),
            (_, '\\' | '[') => {
                out.push('\\');
                out.push(*c);
            }
            _ => out.push(*c),
        }
    }
    out.push(']');
    (out, close + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(glob: &str, path: &str) -> bool {
        Glob::new(glob).unwrap().matches(path)
    }

    #[test]
    fn a_name_without_a_slash_matches_at_any_depth() {
        assert!(matches("*.log", "app.log"));
        assert!(matches("*.log", "logs/deep/app.log"));
        assert!(!matches("*.log", "app.log.txt"));
        assert!(matches("build", "module/build"));
    }

    #[test]
    fn a_slash_anchors_the_pattern_to_its_folder() {
        assert!(matches("/build", "build"));
        assert!(!matches("/build", "module/build"));
        assert!(matches("docs/*.md", "docs/a.md"));
        assert!(!matches("docs/*.md", "src/docs/a.md"));
    }

    #[test]
    fn a_single_star_stays_inside_one_folder() {
        assert!(!matches("docs/*.md", "docs/deep/a.md"));
        assert!(matches("a?c", "abc"));
        assert!(!matches("a?c", "a/c"));
    }

    #[test]
    fn double_stars_cross_folders() {
        assert!(matches("**/generated", "generated"));
        assert!(matches("**/generated", "a/b/generated"));
        assert!(matches("src/**/*.java", "src/A.java"));
        assert!(matches("src/**/*.java", "src/main/java/A.java"));
        assert!(matches("out/**", "out/a/b.class"));
        assert!(!matches("out/**", "out"));
    }

    #[test]
    fn classes_braces_and_escapes_are_understood() {
        assert!(matches("[Bb]uild", "Build"));
        assert!(!matches("[!B]uild", "Build"));
        assert!(matches("*.{ts,tsx}", "app/View.tsx"));
        assert!(!matches("*.{ts,tsx}", "app/View.js"));
        assert!(matches("\\#notes", "#notes"));
        assert!(matches("a+b(1).txt", "a+b(1).txt"));
    }

    #[test]
    fn an_unclosed_bracket_is_a_literal_bracket() {
        assert!(matches("[abc", "[abc"));
    }
}
