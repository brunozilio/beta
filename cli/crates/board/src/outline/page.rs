use crate::outline::heading;

pub struct Page<'a> {
    pub lines: Vec<&'a str>,
    pub fenced: Vec<bool>,
}

impl<'a> Page<'a> {
    pub fn of(plan: &'a str) -> Page<'a> {
        let lines: Vec<&str> = plan.lines().collect();
        let mut open = false;
        let fenced = lines.iter().map(|line| {
            let edge = line.trim_start().starts_with("```");
            open ^= edge;
            edge || open
        });
        Page {
            fenced: fenced.collect(),
            lines,
        }
    }

    fn ends(&self, at: usize, level: Option<usize>, last: bool) -> bool {
        let line = self.lines[at];
        if self.fenced[at] || line.trim().is_empty() {
            return false;
        }
        match (heading(line), level) {
            (Some((found, _)), Some(level)) => found <= level,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => last && !line.starts_with([' ', '\t']),
        }
    }

    pub fn end(&self, from: usize, until: Option<usize>) -> usize {
        let level = heading(self.lines[from]).map(|(level, _)| level);
        let limit = until.unwrap_or(self.lines.len());
        let mut after = from + 1..limit;
        let stop = after.find(|at| self.ends(*at, level, until.is_none()));
        let end = stop.unwrap_or(limit);
        let written = |at: &usize| !self.lines[*at].trim().is_empty();
        (from..end).rev().find(written).map_or(from, |at| at + 1)
    }

    pub fn between(&self, from: usize, to: usize) -> String {
        self.lines[from..to]
            .join("\n")
            .trim_matches('\n')
            .to_string()
    }
}
