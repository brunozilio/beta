use super::Source;

const MAX_PER_FILE: usize = 50;

pub fn fit(shown: &[&Source], budget: usize, notes: &[String]) -> String {
    let Some(top) = shown.first() else {
        return "No declarations found; pass another folder or use grep.".to_string();
    };
    let total: usize = shown
        .iter()
        .map(|source| source.declarations.len().min(MAX_PER_FILE))
        .sum();
    let (mut low, mut high) = (0, total);
    while low < high {
        let middle = (low + high).div_ceil(2);
        if render(shown, middle, notes).len() <= budget {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    if low == 0 {
        return format!(
            "The token budget does not fit even the top file, {}; raise tokens.",
            top.path
        );
    }
    render(shown, low, notes)
}

fn render(shown: &[&Source], lines: usize, notes: &[String]) -> String {
    let mut out = String::new();
    let (mut left, mut started) = (lines, 0);
    for source in shown {
        if left == 0 {
            break;
        }
        started += 1;
        out.push_str(&source.path);
        out.push('\n');
        let listed = source.declarations.len().min(MAX_PER_FILE).min(left);
        for declaration in source.declarations.iter().take(listed) {
            out.push_str(&format!("  {}: {}\n", declaration.line, declaration.text));
        }
        left -= listed;
        let extra = source.declarations.len() - listed;
        if extra > 0 {
            out.push_str(&format!("  ... {extra} more declarations\n"));
        }
    }
    if started < shown.len() {
        out.push_str(&format!(
            "... {} more files ranked lower; raise tokens, narrow folder or set focus\n",
            shown.len() - started
        ));
    }
    for note in notes {
        out.push_str(note);
        out.push('\n');
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::repo_map::declarations::extract;

    fn source(path: &str, text: &str) -> Source {
        Source {
            path: path.to_string(),
            declarations: extract(path, text),
            text: String::new(),
        }
    }

    #[test]
    fn each_file_lists_its_declarations_with_line_numbers() {
        let a = source("a.py", "class A:\n    def run(self):\n");
        let out = fit(&[&a], 1_000, &[]);
        assert_eq!(out, "a.py\n  1: class A:\n  2:     def run(self):");
    }

    #[test]
    fn the_output_stays_within_the_budget_and_says_what_was_left_out() {
        let sources: Vec<Source> = (0..40)
            .map(|index| source(&format!("m{index}.py"), "def one():\ndef two():\n"))
            .collect();
        let shown: Vec<&Source> = sources.iter().collect();
        let out = fit(&shown, 400, &[]);
        assert!(out.len() <= 400, "{}", out.len());
        assert!(out.starts_with("m0.py\n"));
        assert!(out.contains("more files ranked lower"));
        assert!(fit(&shown, 100_000, &[]).contains("m39.py"));
    }

    #[test]
    fn notes_close_the_map() {
        let a = source("a.py", "def f():\n");
        let out = fit(&[&a], 1_000, &["Skipped 2 files.".to_string()]);
        assert!(out.ends_with("Skipped 2 files."));
    }

    #[test]
    fn a_budget_too_small_for_the_top_file_says_to_raise_it() {
        let a = source("a.py", "def f():\n");
        assert!(fit(&[&a], 5, &[]).contains("raise tokens"));
        assert!(fit(&[], 5, &[]).starts_with("No declarations"));
    }

    #[test]
    fn the_last_file_that_fits_shows_only_its_first_declarations() {
        let a = source("a.py", "def first():\n");
        let b = source("b.py", &"def handler():\n".repeat(20));
        let out = fit(&[&a, &b], 120, &[]);
        assert!(out.len() <= 120);
        assert!(out.starts_with("a.py\n  1: def first():\nb.py\n  1: def handler():"));
        assert!(out.ends_with("more declarations"), "{out}");
    }

    #[test]
    fn a_file_with_many_declarations_shows_the_first_ones() {
        let text = "def f():\n".repeat(MAX_PER_FILE + 3);
        let a = source("a.py", &text);
        assert!(fit(&[&a], 100_000, &[]).ends_with("... 3 more declarations"));
    }
}
