mod code;
mod emphasis;
mod rows;

pub use code::{code, json, json_value, laid_out, markup, script};

use super::syntax::{self, Lang};
use super::theme::{Theme, line_count};
use rows::hunk_rows;
use sys::tr;

const TAB: &str = "    ";

pub struct DiffView {
    pub path: String,
    pub created: bool,
    pub added: usize,
    pub removed: usize,
    pub rows: Vec<String>,
}

struct Hunk {
    old: usize,
    new: usize,
    lines: Vec<(char, String)>,
}

struct Ctx<'a> {
    theme: &'a Theme,
    lang: Option<&'static Lang>,
    digits: usize,
    columns: usize,
}

pub fn render(theme: &Theme, diff: &str, columns: usize) -> DiffView {
    let path = diff
        .lines()
        .find_map(|line| line.strip_prefix("+++ "))
        .unwrap_or_default()
        .to_string();
    let hunks = parse(diff);
    let count = |sign: char| {
        hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .filter(|(s, _)| *s == sign)
            .count()
    };
    let (added, removed) = (count('+'), count('-'));
    let ctx = Ctx {
        theme,
        lang: syntax::language(&path),
        digits: digits(&hunks),
        columns: columns.max(1),
    };
    let mut rows = Vec::new();
    for (index, hunk) in hunks.iter().enumerate() {
        if index > 0 {
            rows.push(theme.dim(&format!("{:>width$}", "⋮", width = ctx.digits)));
        }
        rows.extend(hunk_rows(&ctx, hunk));
    }
    let created = removed == 0 && hunks.first().is_some_and(|hunk| hunk.old == 0);
    DiffView {
        path,
        created,
        added,
        removed,
        rows,
    }
}

impl DiffView {
    fn summary(&self, theme: &Theme) -> Vec<String> {
        match self.created {
            true => vec![tr!(
                "Wrote {} to {}",
                line_count(self.added),
                theme.bold(&self.path)
            )],
            false => Vec::new(),
        }
    }

    pub fn question(&self) -> String {
        match self.created {
            true => tr!("Do you want to create {}?", self.path),
            false => tr!("Do you want to make this edit to {}?", self.path),
        }
    }

    pub fn full(&self, theme: &Theme) -> Vec<String> {
        let mut full = self.summary(theme);
        full.extend(self.rows.iter().cloned());
        full
    }

    pub fn capped(
        &self,
        theme: &Theme,
        rows: usize,
        mut out: Vec<String>,
        hint: &str,
    ) -> Vec<String> {
        let hidden = self.rows.len().saturating_sub(rows);
        let rows = if hidden == 0 { self.rows.len() } else { rows };
        out.extend(self.rows.iter().take(rows).cloned());
        if hidden > 0 {
            let more = format!("… +{} {hint}", line_count(hidden));
            out.push(theme.dim(more.trim_end()));
        }
        out
    }
}

pub fn target(diff: &str) -> Option<(&str, bool)> {
    let path = diff.lines().find_map(|line| line.strip_prefix("+++ "))?;
    let mut body = diff
        .lines()
        .filter(|line| !line.starts_with("--- ") && !line.starts_with("+++ "));
    let fresh = body.next()?.starts_with("@@ -0,0 ");
    let created = fresh && !body.any(|line| line.starts_with('-'));
    Some((path, created))
}

pub fn call_label(theme: &Theme, diff: &str) -> Option<String> {
    let (path, created) = target(diff)?;
    if created {
        return Some(format!("{}({path})", theme.bold("Write")));
    }
    let body = diff
        .lines()
        .filter(|line| !line.starts_with("--- ") && !line.starts_with("+++ "));
    let count = |sign: char| body.clone().filter(|line| line.starts_with(sign)).count();
    let added = theme.green(&format!("+{}", count('+')));
    let removed = theme.red(&format!("-{}", count('-')));
    Some(format!(
        "{}({path}) {added} {removed}",
        theme.bold("Update")
    ))
}

fn parse(diff: &str) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    for line in diff.lines() {
        if line.starts_with("--- ") || line.starts_with("+++ ") {
            continue;
        }
        if let Some((old, new)) = hunk_start(line) {
            hunks.push(Hunk {
                old,
                new,
                lines: Vec::new(),
            });
            continue;
        }
        let Some(hunk) = hunks.last_mut() else {
            continue;
        };
        let mut chars = line.chars();
        let sign = chars
            .next()
            .filter(|c| matches!(c, '+' | '-'))
            .unwrap_or(' ');
        let text = if line.is_empty() { "" } else { chars.as_str() };
        hunk.lines.push((sign, text.replace('\t', TAB)));
    }
    hunks
}

fn hunk_start(line: &str) -> Option<(usize, usize)> {
    let ranges = line.strip_prefix("@@ -")?.split(" @@").next()?;
    let (old, new) = ranges.split_once(" +")?;
    let start = |range: &str| range.split(',').next()?.parse::<usize>().ok();
    Some((start(old)?, start(new)?))
}

fn digits(hunks: &[Hunk]) -> usize {
    let last = hunks
        .iter()
        .map(|hunk| hunk.old.max(hunk.new) + hunk.lines.len())
        .max()
        .unwrap_or(1);
    last.to_string().len()
}

#[cfg(test)]
mod tests;
