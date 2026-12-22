const HEAD_LINES: usize = 40;
const TAIL_LINES: usize = 80;
const MARKED_LINES: usize = 20;
const MARKED_CHARS: usize = 300;
const MARKS: [&str; 9] = [
    "ERROR",
    "FAIL",
    "Exception",
    "Caused by",
    "error:",
    "Error:",
    "panicked",
    "Traceback",
    "fatal:",
];

pub fn wrong(line: &str) -> bool {
    MARKS.iter().any(|mark| line.contains(mark))
}

pub fn cut(text: &str, most: usize, hint: &str) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let head_end = head_end(text, most / 4);
    let tail_start = tail_start(text, most / 2).max(head_end);
    let (head, middle, tail) = (
        text.get(..head_end).unwrap_or_default(),
        text.get(head_end..tail_start).unwrap_or_default(),
        text.get(tail_start..).unwrap_or_default(),
    );
    let marked: Vec<String> = middle
        .lines()
        .filter(|line| wrong(line))
        .take(MARKED_LINES)
        .map(|line| line.chars().take(MARKED_CHARS).collect())
        .collect();
    let mut out = ended(head.to_string());
    out.push_str(&format!(
        "... {} lines ({} characters) left out here",
        middle.lines().count(),
        middle.chars().count()
    ));
    out.push('\n');
    if !marked.is_empty() {
        let found = format!("... {} of them look like errors:", marked.len());
        let shown = [&found, &marked.join("\n"), "... the last lines:", ""];
        out.push_str(&shown.join("\n"));
    }
    out = ended(out + tail);
    out.push_str(&format!(
        "... only the first and last lines were kept; {hint}"
    ));
    out
}

fn ended(mut text: String) -> String {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn head_end(text: &str, chars: usize) -> usize {
    let lines = text.match_indices('\n').nth(HEAD_LINES - 1);
    let by_lines = lines.map_or(text.len(), |(at, _)| at + 1);
    let by_chars = text
        .char_indices()
        .nth(chars)
        .map_or(text.len(), |(at, _)| at);
    by_lines.min(by_chars)
}

fn tail_start(text: &str, chars: usize) -> usize {
    let body = text.strip_suffix('\n').unwrap_or(text);
    let lines = body.rmatch_indices('\n').nth(TAIL_LINES - 1);
    let by_lines = lines.map_or(0, |(at, _)| at + 1);
    let kept = text.char_indices().rev().take(chars).last();
    let by_chars = kept.map_or(text.len(), |(at, _)| at);
    by_lines.max(by_chars)
}

#[cfg(test)]
mod tests;
