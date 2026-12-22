use crate::outline::{LONG, STEPS, Step, heading, outline, shown, stepped};
use crate::value::{set, string, whole};
use json::Value;

const SHAPE: &str = "send the plan's steps as a list, each with its text";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub from: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    pub plan: String,
    pub outline: Value,
}

fn edit(step: &Value) -> Result<Edit, String> {
    let words = step
        .get("text")
        .and_then(Value::as_str)
        .ok_or(SHAPE)?
        .trim();
    if words.is_empty() || words.chars().count() > LONG {
        return Err(format!("write each step in 1 to {LONG} characters"));
    }
    if words.chars().any(char::is_control) {
        return Err("write each step on one line of plain text".to_string());
    }
    let from = match step.get("from") {
        None | Some(Value::Null) => None,
        Some(_) => Some(whole(step, "from").and_then(|at| usize::try_from(at).ok())),
    };
    Ok(Edit {
        from: from.map(|at| at.ok_or(SHAPE)).transpose()?,
        text: words.to_string(),
    })
}

pub fn edits(given: &Value) -> Result<Vec<Edit>, String> {
    let steps = given.as_array().ok_or(SHAPE)?;
    if steps.is_empty() {
        return Err("leave at least one step in the plan".to_string());
    }
    if steps.len() > STEPS {
        return Err(format!("keep the plan to {STEPS} steps at most"));
    }
    steps.iter().map(edit).collect()
}

fn known(edits: &[Edit], steps: usize) -> Result<(), String> {
    let mut seen = Vec::new();
    for from in edits.iter().filter_map(|edit| edit.from) {
        if from >= steps || seen.contains(&from) {
            return Err("those steps are not the plan's; open the task again".to_string());
        }
        seen.push(from);
    }
    Ok(())
}

struct Page<'a> {
    lines: Vec<&'a str>,
    fenced: Vec<bool>,
}

impl<'a> Page<'a> {
    fn of(plan: &'a str) -> Page<'a> {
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

    fn end(&self, from: usize, until: Option<usize>) -> usize {
        let level = heading(self.lines[from]).map(|(level, _)| level);
        let limit = until.unwrap_or(self.lines.len());
        let mut after = from + 1..limit;
        let stop = after.find(|at| self.ends(*at, level, until.is_none()));
        let end = stop.unwrap_or(limit);
        let written = |at: &usize| !self.lines[*at].trim().is_empty();
        (from..end).rev().find(written).map_or(from, |at| at + 1)
    }

    fn between(&self, from: usize, to: usize) -> String {
        self.lines[from..to]
            .join("\n")
            .trim_matches('\n')
            .to_string()
    }
}

fn renumbered(prefix: &str, number: usize) -> String {
    let digit = |each: char| each.is_ascii_digit();
    let Some(start) = prefix.find(digit) else {
        return prefix.to_string();
    };
    let rest = prefix[start..].trim_start_matches(digit);
    format!("{}{number}{rest}", &prefix[..start])
}

fn opening<'a>(line: &'a str, step: &Step) -> &'a str {
    line.rfind(&step.text).map_or("", |at| &line[..at])
}

struct Block<'a> {
    prefix: &'a str,
    text: &'a str,
    rest: String,
    after: String,
}

fn blocks<'a>(page: &Page<'a>, steps: &'a [Step]) -> Vec<Block<'a>> {
    let each = steps.iter().enumerate().map(|(at, step)| {
        let next = steps.get(at + 1).map(|next| next.line);
        let end = page.end(step.line, next);
        Block {
            prefix: opening(page.lines[step.line], step),
            text: &step.text,
            rest: page.lines[step.line + 1..end].join("\n"),
            after: next.map_or(String::new(), |next| page.between(end, next)),
        }
    });
    each.collect()
}

fn written(plan: &str, steps: &[Step], edits: &[Edit]) -> String {
    let page = Page::of(plan);
    let blocks = blocks(&page, steps);
    let first = steps[0].line;
    let last = page.end(steps[steps.len() - 1].line, None);
    let kept = |at: usize| edits.iter().any(|edit| edit.from == Some(at));
    let loose = |step: &Step| step.line > 0 && page.lines[step.line - 1].trim().is_empty();
    let gap = if steps.iter().skip(1).any(loose) {
        "\n\n"
    } else {
        "\n"
    };
    let mut parts = vec![page.lines[..first].join("\n").trim_end().to_string()];
    let orphans = blocks.iter().enumerate().take_while(|(at, _)| !kept(*at));
    parts.extend(orphans.map(|(_, block)| block.after.clone()));
    let mut said: Vec<String> = Vec::new();
    for (number, edit) in edits.iter().enumerate() {
        let own = edit.from.map(|from| &blocks[from]);
        let prefix = renumbered(own.unwrap_or(&blocks[0]).prefix, number + 1);
        let same = |block: &&Block| edit.text == block.text.chars().take(LONG).collect::<String>();
        let words = own
            .filter(same)
            .map_or(edit.text.as_str(), |block| block.text);
        said.push(format!("{prefix}{words}"));
        if let Some(line) = said.last_mut()
            && let Some(rest) = own.map(|block| &block.rest).filter(|rest| !rest.is_empty())
        {
            line.push_str(&format!("\n{rest}"));
        }
        let Some(from) = edit.from else { continue };
        let left = (from + 1..blocks.len()).take_while(|at| !kept(*at));
        let after: Vec<&str> = std::iter::once(from)
            .chain(left)
            .map(|at| blocks[at].after.as_str())
            .filter(|after| !after.is_empty())
            .collect();
        if !after.is_empty() {
            parts.push(said.join(gap));
            parts.extend(after.iter().map(|after| after.to_string()));
            said.clear();
        }
    }
    parts.push(said.join(gap));
    parts.push(page.lines[last..].join("\n").trim().to_string());
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

pub fn edited(plan: &str, given: &Value) -> Result<Option<Edited>, String> {
    let mut wanted = edits(given)?;
    let steps = stepped(plan);
    let before = shown(&steps);
    if before.is_empty() {
        return Err("this plan has no steps to change; say what to change instead".to_string());
    }
    known(&wanted, before.len())?;
    let same = |(at, edit): (usize, &Edit)| edit.from == Some(at) && edit.text == before[at].trim();
    if wanted.len() == before.len() && wanted.iter().enumerate().all(same) {
        return Ok(None);
    }
    let texts = wanted.iter().map(|edit| string(&edit.text)).collect();
    wanted.extend((before.len()..steps.len()).map(|at| Edit {
        from: Some(at),
        text: steps[at].text.clone(),
    }));
    let plan = written(plan, &steps, &wanted);
    let mut outline = outline(&plan);
    if outline == Value::Null {
        outline = Value::Object(Vec::new());
    }
    set(&mut outline, "steps", Value::Array(texts));
    Ok(Some(Edited { plan, outline }))
}

#[cfg(test)]
mod tests;
