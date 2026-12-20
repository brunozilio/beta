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

pub(super) fn lines_matching(
    text: &str,
    regex: &Regex,
    multiline: bool,
    fuel: &mut usize,
) -> Result<Vec<usize>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut hits = Vec::new();
    if !multiline {
        for (at, line) in lines.iter().enumerate() {
            if regex.is_match_within(line, fuel)? {
                hits.push(at);
            }
        }
        return Ok(hits);
    }
    let window = |at: usize| lines[at..lines.len().min(at + WINDOW)].join("\n");
    for at in 0..lines.len() {
        if !regex.is_match_within(&window(at), fuel)? {
            continue;
        }
        let last = at + 1 >= lines.len();
        if last
            || !regex.is_match_within(&window(at + 1), fuel)?
            || regex.is_match_within(lines[at], fuel)?
        {
            hits.push(at);
        }
    }
    Ok(hits)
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
        let to = hit
            .saturating_add(context.after)
            .min(lines.len().saturating_sub(1));
        let from = last.map_or(from, |last| from.max(last + 1));
        if last.is_some_and(|last| from > last + 1)
            && context.before.saturating_add(context.after) > 0
        {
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
mod tests;
