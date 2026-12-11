mod emphasis;
mod rows;

use super::syntax::{self, Lang};
use super::theme::{Theme, expand_hint, line_count};
use rows::hunk_rows;
use sys::tr;

const SHOWN_ROWS: usize = 24;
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
    pub fn summary(&self, theme: &Theme) -> String {
        let path = theme.bold(&self.path);
        if self.created {
            return tr!("Wrote {} to {}", line_count(self.added), path);
        }
        let added = theme.green(&format!("+{}", self.added));
        let removed = theme.red(&format!("-{}", self.removed));
        tr!("Updated {} {} {}", path, added, removed)
    }

    pub fn question(&self) -> String {
        match self.created {
            true => tr!("Do you want to create {}?", self.path),
            false => tr!("Do you want to make this edit to {}?", self.path),
        }
    }

    pub fn folded(&self, theme: &Theme) -> (Vec<String>, Vec<String>) {
        let mut full = vec![self.summary(theme)];
        full.extend(self.rows.iter().cloned());
        let short = self.capped(theme, SHOWN_ROWS, full[..1].to_vec(), expand_hint());
        (short, full)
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
    let verb = if created { "Write" } else { "Update" };
    Some(format!("{}({path})", theme.bold(verb)))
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
mod tests {
    use super::{call_label, render, target};
    use crate::theme::{Level, Shade, Theme, strip};

    const DIFF: &str = "--- a.rs\n+++ a.rs\n@@ -9,3 +9,3 @@\n a\n-let x = old(1);\n+let x = new(1);\n d\n@@ -40,1 +40,2 @@\n e\n+g\n";

    #[test]
    fn rows_carry_numbers_signs_and_hunk_breaks() {
        let view = render(&Theme::new(Level::Plain), DIFF, 80);
        assert_eq!(
            view.rows,
            vec![
                " 9   a",
                "10 - let x = old(1);",
                "10 + let x = new(1);",
                "11   d",
                " ⋮",
                "40   e",
                "41 + g",
            ]
        );
        assert_eq!((view.added, view.removed, view.created), (2, 1, false));
        assert_eq!(view.path, "a.rs");
    }

    #[test]
    fn the_call_is_named_by_what_it_does_to_the_file() {
        let plain = Theme::new(Level::Plain);
        assert_eq!(target(DIFF), Some(("a.rs", false)));
        assert_eq!(call_label(&plain, DIFF).unwrap(), "Update(a.rs)");
        let created = "--- n.rs\n+++ n.rs\n@@ -0,0 +1,1 @@\n+x\n";
        assert_eq!(call_label(&plain, created).unwrap(), "Write(n.rs)");
        assert_eq!(call_label(&plain, "nothing"), None);
    }

    #[test]
    fn long_lines_wrap_under_the_code_and_keep_their_background() {
        let theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        let diff = "--- f\n+++ f\n@@ -0,0 +1,1 @@\n+abcdefghij\n";
        let view = render(&theme, diff, 9);
        let plain: Vec<String> = view.rows.iter().map(|row| strip(row)).collect();
        assert_eq!(plain, vec!["1 + abcde", "    fghij"]);
        assert!(view.rows[1].starts_with("\x1b[0;38;2;110;205;125;48;2;22;58;28m    "));
        assert!(view.created);
    }

    #[test]
    fn changed_lines_get_syntax_colours_over_their_background() {
        let theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        let view = render(&theme, DIFF, 80);
        assert!(view.rows[2].contains("\x1b[0;38;2;198;120;221;48;2;22;58;28mlet"));
        assert!(view.rows[2].contains("\x1b[0;38;2;97;175;239;48;2;38;108;50mnew"));
    }

    #[test]
    fn capped_hides_the_rest_behind_a_hint() {
        let diff = format!("--- f\n+++ f\n@@ -0,0 +1,30 @@\n{}", "+x\n".repeat(30));
        let theme = Theme::new(Level::Plain);
        let view = render(&theme, &diff, 80);
        let (short, full) = view.folded(&theme);
        assert_eq!(full.len(), 31);
        assert_eq!(short.len(), 26);
        assert_eq!(short[0], "Wrote 30 lines to f");
    }
}
