use json::Value;
use sdk::estimate::text_tokens;
use sdk::{Block, Message, Role};

const BLOCKED: &str = "blocked by the ";
const GUARDRAIL: &str = " guardrail";
const DECLINED: &str = "the person declined";
const CANCELLED: &str = "the person cancelled";
const UNATTENDED: &str = "this call needs the person's approval";
const ASK_USER: &str = "AskUserQuestion";
const SKILL: &str = "Skill";
const READS: [&str; 1] = ["Read"];
const WRITES: [&str; 2] = ["Write", "Edit"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub folder: String,
    pub sha: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seen {
    pub turns: u64,
    pub steps: u64,
    pub calls: u64,
    pub errors: u64,
    pub tools: Vec<(String, u64)>,
    pub skills: Vec<(String, u64)>,
    pub blocked: Vec<(String, u64)>,
    pub declined: u64,
    pub cancelled: u64,
    pub unattended: u64,
    pub asked: u64,
    pub intervened: u64,
    pub memory_reads: u64,
    pub memory_writes: u64,
    pub visible: u64,
    pub commits: Vec<Commit>,
    pub pulls: Vec<String>,
}

fn tally(counts: &mut Vec<(String, u64)>, name: &str) {
    match counts.iter_mut().find(|(known, _)| known == name) {
        Some((_, count)) => *count += 1,
        None => counts.push((name.to_string(), 1)),
    }
}

fn opens_turn(message: &Message) -> bool {
    message.role == Role::User && matches!(message.blocks.first(), Some(Block::Text(_)))
}

struct Used<'a> {
    name: &'a str,
    input: &'a Value,
}

fn input_text<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(Value::as_str).unwrap_or("")
}

fn in_memory(path: &str) -> bool {
    path.contains(&format!("{}/memory/", toolbox::brand::FOLDER))
}

impl Seen {
    pub fn read(messages: &[Message]) -> Seen {
        let mut seen = Seen::default();
        let mut used: Vec<(&str, Used)> = Vec::new();
        let mut touched = false;
        for message in messages {
            if opens_turn(message) {
                seen.close(&mut touched);
                seen.turns += 1;
            }
            if message.role == Role::Assistant {
                seen.steps += 1;
            }
            for block in &message.blocks {
                touched |= seen.block(block, &mut used);
            }
        }
        seen.close(&mut touched);
        seen
    }

    fn close(&mut self, touched: &mut bool) {
        if *touched {
            self.intervened += 1;
        }
        *touched = false;
    }

    fn block<'a>(&mut self, block: &'a Block, used: &mut Vec<(&'a str, Used<'a>)>) -> bool {
        match block {
            Block::Text(text) => {
                self.visible += text_tokens(text.len());
                false
            }
            Block::ToolUse { id, name, input } => {
                self.visible += text_tokens(input.to_json().len());
                self.used(name, input);
                used.push((id, Used { name, input }));
                name == ASK_USER
            }
            Block::ToolResult {
                id,
                content,
                is_error,
                ..
            } => {
                let call = used.iter().find(|(known, _)| known == id);
                let call = call.map(|(_, call)| call);
                self.result(call, content, *is_error)
            }
            _ => false,
        }
    }

    fn used(&mut self, name: &str, input: &Value) {
        self.calls += 1;
        tally(&mut self.tools, name);
        if name == ASK_USER {
            self.asked += 1;
        }
        let path = match input_text(input, "file_path") {
            "" => input_text(input, "path"),
            given => given,
        };
        if in_memory(path) && READS.contains(&name) {
            self.memory_reads += 1;
        }
        if in_memory(path) && WRITES.contains(&name) {
            self.memory_writes += 1;
        }
    }

    fn result(&mut self, call: Option<&Used>, content: &str, failed: bool) -> bool {
        if !failed {
            if let Some(call) = call {
                self.ran(call, content);
            }
            return false;
        }
        if let Some(rail) = guardrail(content) {
            tally(&mut self.blocked, rail);
            return false;
        }
        if content.starts_with(DECLINED) {
            self.declined += 1;
            return true;
        }
        if content.starts_with(CANCELLED) {
            self.cancelled += 1;
            return true;
        }
        if content.starts_with(UNATTENDED) {
            self.unattended += 1;
            return false;
        }
        self.errors += 1;
        false
    }

    fn ran(&mut self, call: &Used, content: &str) {
        if call.name == SKILL {
            tally(&mut self.skills, input_text(call.input, "skill"));
        }
        if call.name != "Bash" {
            return;
        }
        let command = input_text(call.input, "command");
        let folder = input_text(call.input, "folder");
        if command.contains("git commit") {
            let made = content.lines().filter_map(committed);
            self.commits.extend(made.map(|sha| Commit {
                folder: folder.to_string(),
                sha,
            }));
        }
        if command.contains("gh pr create") {
            self.pulls
                .extend(content.split_whitespace().filter_map(pull));
        }
    }
}

fn guardrail(content: &str) -> Option<&str> {
    let rest = content.strip_prefix(BLOCKED)?;
    let end = rest.find(GUARDRAIL)?;
    Some(&rest[..end])
}

fn committed(line: &str) -> Option<String> {
    let inside = line.trim().strip_prefix('[')?;
    let inside = &inside[..inside.find(']')?];
    let sha = inside.split_whitespace().last()?;
    let hex = sha.chars().all(|letter| letter.is_ascii_hexdigit());
    (inside.contains(' ') && hex && (7..=40).contains(&sha.len())).then(|| sha.to_string())
}

fn pull(word: &str) -> Option<String> {
    let word = word.trim_matches(|letter: char| !letter.is_ascii_alphanumeric());
    let (_, number) = word.strip_prefix("https://")?.rsplit_once("/pull/")?;
    let digits = !number.is_empty() && number.chars().all(|letter| letter.is_ascii_digit());
    digits.then(|| word.to_string())
}

#[cfg(test)]
mod tests;
