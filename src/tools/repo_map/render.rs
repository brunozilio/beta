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
mod tests;
