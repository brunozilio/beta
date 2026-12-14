use super::held;
use super::hooked::{AFTER, Group, Reminded, START, context, done};
use json::Value;
use sdk::{Past, ToolCtx};
use std::sync::Mutex;

const SHELLS: [&str; 5] = ["sh:", "bash:", "zsh:", "/bin/sh:", "/bin/bash:"];
const SYNTAX: [&str; 6] = [
    "syntax error",
    "unexpected eof",
    "unexpected end of file",
    "unterminated quoted string",
    "unmatched",
    "bad substitution",
];
const NO_REPOSITORY: &str = "not a git repository";

const UNPARSED: &str = "The shell could not parse that command. Do not add another layer of escaping: write the script to a file with Write and run the file, or pass the text through a quoted heredoc (`<<'EOF'`).";

#[derive(Default)]
struct State {
    absent: Vec<String>,
}

#[derive(Default)]
pub struct Shell {
    state: Mutex<State>,
}

impl Shell {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("shell", self)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .on(AFTER, |me, ctx, event| {
                let (past, text) = done(event)?;
                context(me.output(ctx.tools, past, text, ctx.main))
            })
            .done()
    }

    fn begin(&self) {
        *held(&self.state) = State::default();
    }

    fn output(&self, _ctx: &ToolCtx, past: &Past, text: &str, _main: bool) -> Option<String> {
        command(past)?;
        if past.ok {
            return None;
        }
        self.failed(text)
    }
}

impl Shell {
    fn failed(&self, text: &str) -> Option<String> {
        let lower = text.to_lowercase();
        if lower.lines().any(unparsed) {
            return Some(UNPARSED.to_string());
        }
        let missing = missing(&lower)?;
        let mut state = held(&self.state);
        if state.absent.contains(&missing) {
            return Some(format!(
                "You already found that `{missing}` is not available here and checked again. Stop looking for it in this task: use what is here, and say it is missing if the task needs it."
            ));
        }
        state.absent.push(missing.clone());
        Some(format!(
            "`{missing}` is not available here. Do not check for it again in this task: use a tool that is here, and say it is missing if the task needs it."
        ))
    }
}

fn command(past: &Past) -> Option<String> {
    if past.tool != "Bash" {
        return None;
    }
    let args = json::parse(&past.args).ok()?;
    let command = args.get("command").and_then(Value::as_str)?;
    Some(command.to_string())
}

fn unparsed(line: &str) -> bool {
    let line = line.trim_start();
    SHELLS.iter().any(|shell| line.starts_with(shell))
        && SYNTAX.iter().any(|sign| line.contains(sign))
}

fn missing(lower: &str) -> Option<String> {
    if lower.contains(NO_REPOSITORY) {
        return Some("git repository".to_string());
    }
    lower.lines().find_map(not_found)
}

fn not_found(line: &str) -> Option<String> {
    if let Some((_, name)) = line.split_once("command not found: ") {
        return named(name);
    }
    let head = line
        .strip_suffix(": command not found")
        .or_else(|| line.strip_suffix(": not found"))?;
    named(head.rsplit(": ").next()?)
}

fn named(name: &str) -> Option<String> {
    let name = name.trim();
    let plain = !name.is_empty() && !name.contains(char::is_whitespace);
    plain.then(|| name.to_string())
}

#[cfg(test)]
mod tests;
