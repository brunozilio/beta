use super::paths::led;
use super::{LONG, Page, STEPS, Step, bullet, heading, ordered};

const GOAL: usize = 600;
const GOALED: [&str; 6] = [
    "goal",
    "summary",
    "context",
    "overview",
    "objective",
    "problem",
];

pub struct Section {
    pub title: String,
    pub text: String,
}

#[derive(Default)]
pub struct Rest {
    pub goal: String,
    pub heading: String,
    pub details: Vec<String>,
    pub before: Vec<Section>,
    pub after: Vec<Section>,
}

struct Piece<'a> {
    level: usize,
    title: &'a str,
    lines: Vec<&'a str>,
    used: bool,
    late: bool,
}

impl Piece<'_> {
    fn text(&self) -> String {
        dedented(&self.lines)
    }

    fn files(&self) -> bool {
        let top = |line: &&&str| !line.trim().is_empty() && !line.starts_with([' ', '\t']);
        let items = self.lines.iter().filter(top);
        let items = items.map(|line| bullet(line).or_else(|| ordered(line).map(|(_, item)| item)));
        let Some(items) = items.collect::<Option<Vec<_>>>() else {
            return false;
        };
        let paths = items.iter().filter(|item| led(item)).count();
        !self.title.is_empty() && paths > 0 && paths * 3 >= items.len() * 2
    }
}

fn dedented(lines: &[&str]) -> String {
    let full = lines.iter().filter(|line| !line.trim().is_empty());
    let deep = full.map(|line| line.len() - line.trim_start_matches(' ').len());
    let deep = deep.min().unwrap_or(0);
    let cut = lines.iter().map(|line| line.get(deep..).unwrap_or(""));
    let joined = cut.collect::<Vec<_>>().join("\n");
    joined.trim_matches('\n').trim_end().to_string()
}

fn plain(line: &str) -> bool {
    let flat = line.trim_start();
    let marked = flat.starts_with("```") || flat.starts_with(['|', '>']);
    !marked && ordered(flat).is_none() && bullet(flat).is_none() && line.len() - flat.len() < 2
}

struct Reading<'a> {
    page: Page<'a>,
    used: Vec<bool>,
}

impl<'a> Reading<'a> {
    fn take(&mut self, from: usize, to: usize) {
        self.used[from..to].fill(true);
    }

    fn head(&self, at: usize) -> Option<(usize, &'a str)> {
        heading(self.page.lines[at]).filter(|_| !self.page.fenced[at])
    }

    fn details(&mut self, steps: &[Step]) -> Vec<String> {
        let mut all = Vec::new();
        for (at, step) in steps.iter().take(STEPS).enumerate() {
            let next = steps.get(at + 1).map(|next| next.line);
            let end = self.page.end(step.line, next);
            self.take(step.line, end);
            let under = dedented(&self.page.lines[step.line + 1..end]);
            let long = step.text.chars().count() > LONG;
            let whole = if long { step.text.as_str() } else { "" };
            let parts = [whole, &under].map(str::trim_end);
            let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
            all.push(parts.join("\n\n"));
        }
        all
    }

    fn pieces(&self, first: usize) -> Vec<Piece<'a>> {
        let piece = |level, title, late| Piece {
            level,
            title,
            late,
            lines: Vec::new(),
            used: false,
        };
        let mut all = vec![piece(0, "", false)];
        for (at, line) in self.page.lines.iter().enumerate() {
            if at == first {
                let level = all.last().map_or(0, |last| last.level);
                all.push(piece(level, "", true));
            }
            match self.head(at).filter(|_| !self.used[at]) {
                Some((level, title)) => all.push(piece(level, title, at > first)),
                None => {
                    let Some(last) = all.last_mut() else { continue };
                    if self.used[at] {
                        last.used = true;
                        last.lines.push("");
                    } else {
                        last.lines.push(line);
                    }
                }
            }
        }
        all
    }
}

fn goal(pieces: &mut [Piece]) -> String {
    let full = |piece: &&mut Piece| !piece.text().is_empty() || !piece.title.is_empty();
    let Some(first) = pieces.iter_mut().find(full).filter(|piece| !piece.late) else {
        return String::new();
    };
    let start = first.lines.iter().position(|line| !line.trim().is_empty());
    let Some(start) = start else {
        return String::new();
    };
    let lines = first.lines[start..].iter();
    let count = lines
        .take_while(|line| !line.trim().is_empty() && plain(line))
        .count();
    let end = start + count;
    let alone = first.lines[end..].iter().all(|line| line.trim().is_empty());
    let ended = first
        .lines
        .get(end)
        .is_none_or(|line| line.trim().is_empty());
    let known = GOALED.contains(&first.title.to_lowercase().as_str()) && alone;
    let said: Vec<&str> = first.lines[start..end]
        .iter()
        .map(|line| line.trim())
        .collect();
    let said = said.join(" ");
    if !ended || !(first.title.is_empty() || known) || said.chars().count() > GOAL {
        return String::new();
    }
    first.lines.drain(..end);
    first.used = true;
    said
}

fn sections(pieces: &[Piece], late: bool, headed: bool) -> Vec<Section> {
    let mut all: Vec<Section> = Vec::new();
    let mut root = None;
    for (at, piece) in pieces.iter().enumerate() {
        if root.is_some_and(|level| piece.level <= level) {
            root = None;
        }
        let text = piece.text();
        let steps = |each: &Piece| headed && each.late && each.title.is_empty();
        let inner = pieces[at + 1..].iter();
        let mut inner = inner.take_while(|each| each.level > piece.level || steps(each));
        let shown = piece.used || inner.any(|each| each.used);
        if piece.late != late || (text.is_empty() && (shown || piece.title.is_empty())) {
            continue;
        }
        match all.last_mut().filter(|_| root.is_some()) {
            Some(last) => {
                let mark = "#".repeat(piece.level);
                let whole = format!("{}\n\n{mark} {}\n\n{text}", last.text, piece.title);
                last.text = whole.trim().to_string();
            }
            None => {
                root = (!piece.title.is_empty()).then_some(piece.level);
                all.push(Section {
                    title: piece.title.to_string(),
                    text,
                });
            }
        }
    }
    all
}

fn above(pieces: &[Piece], stepped: Option<usize>) -> String {
    let early = pieces.iter().take_while(|piece| !piece.late);
    let last = early.last().filter(|piece| piece.text().is_empty());
    let last = last.filter(|piece| stepped.is_none_or(|level| piece.level < level));
    last.map_or(String::new(), |piece| piece.title.to_string())
}

impl Rest {
    pub fn of(plan: &str, titled: Option<usize>, steps: &[Step]) -> Rest {
        let page = Page::of(plan);
        let used = vec![false; page.lines.len()];
        let mut reading = Reading { page, used };
        if let Some(at) = titled {
            reading.take(at, at + 1);
        }
        let first = steps.first().map_or(0, |step| step.line);
        let details = reading.details(steps);
        let mut pieces = reading.pieces(first);
        for piece in pieces.iter_mut().filter(|piece| piece.files()) {
            piece.lines.clear();
            piece.used = true;
        }
        let goal = goal(&mut pieces);
        let level = reading.head(first).map(|(level, _)| level);
        let heading = above(&pieces, level);
        let headed = !heading.is_empty();
        Rest {
            before: sections(&pieces, false, headed),
            after: sections(&pieces, true, headed),
            heading,
            goal,
            details,
        }
    }
}
