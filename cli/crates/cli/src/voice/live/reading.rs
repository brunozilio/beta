const FENCE: &str = "```";
const ENDS: [char; 4] = ['.', '!', '?', ';'];

#[derive(Default)]
pub struct Reading {
    raw: String,
    fenced: bool,
}

fn link_free(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find("](").map(|at| open + at) else {
            break;
        };
        let Some(end) = rest[close..].find(')').map(|at| close + at) else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..close]);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn marker_free(line: &str) -> &str {
    let line = line.trim_start();
    let line = line.trim_start_matches('#').trim_start_matches('>');
    let line = line.trim_start();
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return rest;
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    match digits > 0 && line[digits..].starts_with(". ") {
        true => &line[digits + 2..],
        false => line,
    }
}

pub fn plain(line: &str) -> String {
    let words = link_free(marker_free(line));
    let words = words
        .split_whitespace()
        .filter(|word| !word.contains("://"))
        .collect::<Vec<_>>()
        .join(" ");
    let kept: String = words
        .chars()
        .filter(|letter| !matches!(letter, '*' | '_' | '`' | '#'))
        .map(|letter| if letter == '|' { ',' } else { letter })
        .collect();
    kept.trim_matches(|letter: char| letter == ',' || letter.is_whitespace())
        .to_string()
}

fn sentence_end(text: &str) -> Option<usize> {
    let mut found = None;
    let mut letters = text.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        let spaced = letters.peek().is_some_and(|(_, next)| next.is_whitespace());
        if ENDS.contains(&letter) && spaced {
            found = Some(at + letter.len_utf8());
        }
    }
    found
}

impl Reading {
    pub fn add(&mut self, piece: &str) {
        self.raw.push_str(piece);
    }

    pub fn waiting(&self) -> bool {
        !self.raw.trim().is_empty()
    }

    fn line(&mut self, line: &str, out: &mut Vec<String>) {
        if line.trim_start().starts_with(FENCE) {
            self.fenced = !self.fenced;
            return;
        }
        if !self.fenced {
            let said = plain(line);
            if said.chars().any(char::is_alphanumeric) {
                out.push(said);
            }
        }
    }

    pub fn ready(&mut self, all: bool) -> Option<String> {
        let mut out = Vec::new();
        while let Some(end) = self.raw.find('\n') {
            let line: String = self.raw.drain(..=end).collect();
            self.line(&line, &mut out);
        }
        let open = self.raw.trim_start().starts_with('`') || self.fenced;
        let cut = match all {
            true => Some(self.raw.len()),
            false if open => None,
            false => sentence_end(&self.raw),
        };
        if let Some(cut) = cut {
            let part: String = self.raw.drain(..cut).collect();
            self.line(&part, &mut out);
        }
        if all {
            self.fenced = false;
        }
        (!out.is_empty()).then(|| out.join("\n"))
    }
}

#[cfg(test)]
mod tests;
