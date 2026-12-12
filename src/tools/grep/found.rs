use regex::Regex;

const WINDOW: usize = 20;
const TYPES: [(&str, &[&str]); 24] = [
    ("js", &["js", "jsx", "mjs", "cjs"]),
    ("ts", &["ts", "tsx", "mts", "cts"]),
    ("py", &["py", "pyi"]),
    ("rust", &["rs"]),
    ("java", &["java"]),
    ("go", &["go"]),
    ("kotlin", &["kt", "kts"]),
    ("cs", &["cs"]),
    ("rb", &["rb"]),
    ("php", &["php"]),
    ("c", &["c", "h"]),
    ("cpp", &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "h"]),
    ("swift", &["swift"]),
    ("scala", &["scala"]),
    ("md", &["md", "markdown"]),
    ("json", &["json"]),
    ("yaml", &["yml", "yaml"]),
    ("toml", &["toml"]),
    ("sh", &["sh", "bash", "zsh"]),
    ("html", &["html", "htm"]),
    ("css", &["css", "scss", "sass", "less"]),
    ("sql", &["sql"]),
    ("xml", &["xml"]),
    ("vue", &["vue"]),
];

pub(super) fn of_type(kind: &str, path: &str) -> Result<bool, String> {
    let Some((_, endings)) = TYPES.iter().find(|(name, _)| *name == kind) else {
        let known: Vec<&str> = TYPES.iter().map(|(name, _)| *name).collect();
        return Err(format!(
            "type {kind} is not known; use one of {} or pass glob instead",
            known.join(", ")
        ));
    };
    let ending = path
        .rsplit_once('.')
        .map(|(_, ending)| ending)
        .unwrap_or("");
    Ok(endings.contains(&ending))
}

pub(super) fn lines_matching(text: &str, regex: &Regex, multiline: bool) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().collect();
    if !multiline {
        let hits = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| regex.is_match(line));
        return hits.map(|(at, _)| at).collect();
    }
    let window = |at: usize| lines[at..lines.len().min(at + WINDOW)].join("\n");
    (0..lines.len())
        .filter(|at| regex.is_match(&window(*at)))
        .filter(|at| {
            at + 1 >= lines.len() || !regex.is_match(&window(at + 1)) || regex.is_match(lines[*at])
        })
        .collect()
}

pub(super) struct Context {
    pub(super) before: usize,
    pub(super) after: usize,
    pub(super) numbered: bool,
}

pub(super) fn content(path: &str, text: &str, hits: &[usize], context: &Context) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut shown: Vec<String> = Vec::new();
    let mut last: Option<usize> = None;
    for &hit in hits {
        let from = hit.saturating_sub(context.before);
        let to = (hit + context.after).min(lines.len().saturating_sub(1));
        let from = last.map_or(from, |last| from.max(last + 1));
        if last.is_some_and(|last| from > last + 1) && (context.before + context.after) > 0 {
            shown.push("--".to_string());
        }
        for (at, line) in lines.iter().enumerate().take(to + 1).skip(from) {
            let mark = if hits.contains(&at) { ':' } else { '-' };
            shown.push(match context.numbered {
                true => format!("{path}{mark}{}{mark}{line}", at + 1),
                false => format!("{path}{mark}{line}"),
            });
        }
        last = Some(to);
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_names_the_endings_it_covers() {
        assert_eq!(of_type("ts", "web/a.tsx"), Ok(true));
        assert_eq!(of_type("rust", "a.ts"), Ok(false));
        assert!(
            of_type("cobol", "a.cbl")
                .unwrap_err()
                .contains("pass glob instead")
        );
    }

    #[test]
    fn context_lines_go_around_each_match_with_a_separator_between_groups() {
        let text = "a\nhit\nb\nc\nd\ne\nhit\nf\n";
        let context = Context {
            before: 1,
            after: 1,
            numbered: true,
        };
        let shown = content("x", text, &[1, 6], &context);
        assert_eq!(
            shown,
            [
                "x-1-a", "x:2:hit", "x-3-b", "--", "x-6-e", "x:7:hit", "x-8-f"
            ]
        );
    }

    #[test]
    fn a_multiline_pattern_is_found_at_the_line_it_starts() {
        let regex = Regex::new("open\\s+close", false).unwrap();
        let text = "x\nopen\nclose\ny\n";
        assert_eq!(lines_matching(text, &regex, true), [1]);
        assert!(lines_matching(text, &regex, false).is_empty());
    }
}
