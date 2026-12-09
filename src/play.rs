use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use json::Value;
use ui::diffview;
use ui::terminal::{Mode, OBSERVER_ICON, THINKING, THOUGHT_ICON, Terminal};
use ui::theme::{self, BRANCH_INDENT, EXPAND_HINT, Theme, TodoLine, TodoStatus};

use crate::app::lock;
use crate::script::Step;

pub const AGENT_TOOL: &str = "agent";
pub const ASK_TOOL: &str = "ask_user";
pub const TODO_TOOL: &str = "todo_write";
pub const DENIED: &str = "The user denied this call. Ask what to do instead.";
const DISMISSED: &str = "The user dismissed the question.";
const REPORT_HINT: &str = "(click or ctrl+o to read the report)";
const SLICE: Duration = Duration::from_millis(10);
const WORK: u32 = 30;
const CALL_TOKENS: u64 = 60;
const AGENT_TOKENS: u64 = 850;
const DIALOG_EDGES: usize = 5;
const DIALOG_CHROME: usize = 9;
const DIALOG_MIN_ROWS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Done,
    Cancelled,
}

pub struct Player<'a, W: Write> {
    pub ui: &'a Mutex<Terminal<W>>,
    pub cancel: &'a AtomicBool,
    pub allowed: &'a Mutex<Vec<String>>,
    pub spent: &'a AtomicU64,
    pub pace: Duration,
}

impl<W: Write> Player<'_, W> {
    pub fn play(&self, steps: &[Step]) -> Result<Stop, String> {
        for step in steps {
            if self.cancelled() {
                return Ok(Stop::Cancelled);
            }
            self.step(step)?;
        }
        Ok(match self.cancelled() {
            true => Stop::Cancelled,
            false => Stop::Done,
        })
    }

    fn step(&self, step: &Step) -> Result<(), String> {
        match step {
            Step::Think(text) => self.stream(text, true),
            Step::Say(text) => self.stream(text, false),
            Step::Call {
                name,
                args,
                ok,
                result,
                ask,
            } => {
                let args = json::parse(args)?;
                self.call(name, &args, None)?;
                if *ask && !self.approve(name, &args, None)? {
                    return self.result(name, false, DENIED);
                }
                if !self.rest(WORK) {
                    return Ok(());
                }
                self.result(name, *ok, result)
            }
            Step::Edit { name, args, diff } => {
                let args = json::parse(args)?;
                self.call(name, &args, Some(diff))?;
                if !self.approve(name, &args, Some(diff))? {
                    return self.result(name, false, DENIED);
                }
                if !self.rest(WORK) {
                    return Ok(());
                }
                self.diff_result(name, diff)
            }
            Step::Tasks(tasks) => self.tasks(tasks),
            Step::Agent {
                agent,
                description,
                prompt,
                steps,
                report,
            } => self.agent(agent, description, prompt, steps, report),
            Step::Ask {
                question,
                choices,
                multi,
            } => self.ask(question, choices, *multi),
            Step::Observer { note, reasoning } => self.observer(note, reasoning),
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn rest(&self, units: u32) -> bool {
        let mut left = self.pace * units;
        while !left.is_zero() && !self.cancelled() {
            let nap = left.min(SLICE);
            thread::sleep(nap);
            left -= nap;
        }
        !self.cancelled()
    }

    fn spend(&self, term: &mut Terminal<W>, tokens: u64) {
        term.add_tokens(tokens);
        self.spent.fetch_add(tokens, Ordering::SeqCst);
    }

    fn stream(&self, text: &str, thinking: bool) -> Result<(), String> {
        for chunk in text.split_inclusive(' ') {
            if !self.rest(1) {
                return Ok(());
            }
            let mut term = lock(self.ui);
            term.stream(chunk, thinking)?;
            self.spend(&mut term, 1);
        }
        Ok(())
    }

    fn call(&self, name: &str, args: &Value, preview: Option<&str>) -> Result<(), String> {
        let mut term = lock(self.ui);
        let theme = *term.theme();
        let columns = term.columns();
        term.set_label(name)?;
        let line = match preview.and_then(|diff| diffview::call_label(&theme, diff)) {
            Some(label) => {
                let line = format!("{} {label}", theme.green(theme::BULLET));
                theme::hang(&line, columns).join("\n")
            }
            None => theme::call_line(&theme, name, args, columns),
        };
        self.spend(&mut term, CALL_TOKENS);
        term.print_call(name, &line)
    }

    fn result(&self, name: &str, ok: bool, text: &str) -> Result<(), String> {
        let mut term = lock(self.ui);
        let theme = *term.theme();
        let short = theme::result_preview(&theme, text, !ok, term.columns());
        let full = theme::result_full(&theme, text, !ok);
        self.spend(&mut term, words(text));
        term.attach_result(
            name,
            &theme::branch(&theme, &short),
            &theme::branch(&theme, &full),
        )?;
        term.set_label(THINKING)
    }

    fn diff_result(&self, name: &str, diff: &str) -> Result<(), String> {
        let mut term = lock(self.ui);
        let theme = *term.theme();
        let columns = term.columns().saturating_sub(BRANCH_INDENT);
        let (short, full) = diffview::render(&theme, diff, columns).folded(&theme);
        self.spend(&mut term, words(diff));
        term.attach_result(
            name,
            &theme::branch(&theme, &short),
            &theme::branch(&theme, &full),
        )?;
        term.set_label(THINKING)
    }

    fn approve(&self, name: &str, args: &Value, diff: Option<&str>) -> Result<bool, String> {
        let mut term = lock(self.ui);
        let waved = match (term.mode(), diff) {
            (Mode::Bypass, _) | (Mode::AcceptEdits, Some(_)) => true,
            _ => lock(self.allowed).iter().any(|known| known == name),
        };
        if waved {
            return Ok(true);
        }
        let always = format!("Always allow {name} in this project");
        let choices = ["Yes", always.as_str(), "No"];
        let (title, body) = match diff {
            Some(diff) => diff_prompt(&term, diff, choices.len()),
            None => call_prompt(&term, name, args),
        };
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        match term.choose(title, &body, &choices)? {
            Some(0) => Ok(true),
            Some(1) => {
                lock(self.allowed).push(name.to_string());
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn tasks(&self, tasks: &[(&str, TodoStatus)]) -> Result<(), String> {
        let lines: Vec<TodoLine> = tasks
            .iter()
            .map(|(content, status)| TodoLine {
                content: content.to_string(),
                status: *status,
            })
            .collect();
        self.call(TODO_TOOL, &todo_args(tasks), None)?;
        let plain = Theme::new(theme::Level::Plain);
        let text = theme::todo_lines(&plain, &lines).join("\n");
        lock(self.ui).set_tasks(lines);
        self.result(TODO_TOOL, true, &text)
    }

    fn agent(
        &self,
        agent: &str,
        description: &str,
        prompt: &str,
        steps: &[&str],
        report: &str,
    ) -> Result<(), String> {
        let args = object(&[("description", description), ("prompt", prompt)]);
        {
            let mut term = lock(self.ui);
            let theme = *term.theme();
            let columns = term.columns();
            term.agent_start(description)?;
            term.set_label(description)?;
            term.print_call(AGENT_TOOL, &theme::call_line(&theme, agent, &args, columns))?;
        }
        for step in steps {
            if !self.rest(WORK) {
                return Ok(());
            }
            let mut term = lock(self.ui);
            term.agent_step(description, step)?;
            term.agent_tokens(description, AGENT_TOKENS);
            self.spent.fetch_add(AGENT_TOKENS, Ordering::SeqCst);
        }
        if !self.rest(WORK) {
            return Ok(());
        }
        let mut term = lock(self.ui);
        let theme = *term.theme();
        let mut full = theme::result_full(&theme, report, false);
        let short = match term.agent_done() {
            Some(done) => {
                full.insert(0, done.clone());
                vec![done, theme.dim(REPORT_HINT)]
            }
            None => theme::result_preview(&theme, report, false, term.columns()),
        };
        term.attach_result(
            AGENT_TOOL,
            &theme::branch(&theme, &short),
            &theme::branch(&theme, &full),
        )?;
        term.set_label(THINKING)
    }

    fn ask(&self, question: &str, choices: &[(&str, &str)], multi: bool) -> Result<(), String> {
        self.call(ASK_TOOL, &object(&[("question", question)]), None)?;
        let labels: Vec<&str> = choices.iter().map(|(label, _)| *label).collect();
        let hints: Vec<&str> = choices.iter().map(|(_, hint)| *hint).collect();
        let answer = lock(self.ui).ask(question, &labels, &hints, multi)?;
        match answer {
            Some(picked) => {
                let text = format!("User answered: {}", picked.join(", "));
                self.result(ASK_TOOL, true, &text)
            }
            None => self.result(ASK_TOOL, false, DISMISSED),
        }
    }

    fn observer(&self, note: &str, reasoning: &str) -> Result<(), String> {
        if !self.rest(WORK) {
            return Ok(());
        }
        let mut term = lock(self.ui);
        let theme = *term.theme();
        let label = theme.bold(&theme.cyan(&format!("{OBSERVER_ICON} Observer")));
        let lines: Vec<String> = note.split('\n').map(|line| theme.cyan(line)).collect();
        term.print(&format!("{label}\n{}", theme::branch(&theme, &lines)))?;
        let (short, full) = reasoning_fold(&theme, reasoning);
        term.attach_folded(&short, &full)
    }
}

fn call_prompt<W: Write>(
    term: &Terminal<W>,
    name: &str,
    args: &Value,
) -> (&'static str, Vec<String>) {
    let columns = term.columns().saturating_sub(DIALOG_EDGES);
    let body = theme::call_fields(term.theme(), name, args, columns);
    ("Allow this tool call?", body)
}

fn diff_prompt<W: Write>(
    term: &Terminal<W>,
    diff: &str,
    choices: usize,
) -> (&'static str, Vec<String>) {
    let theme = term.theme();
    let view = diffview::render(theme, diff, term.columns().saturating_sub(DIALOG_EDGES));
    let room = term
        .rows()
        .saturating_sub(DIALOG_CHROME + choices)
        .max(DIALOG_MIN_ROWS);
    let mut body = view.capped(theme, room, Vec::new(), "");
    body.push(String::new());
    body.push(view.question());
    let title = match view.created {
        true => "Create file",
        false => "Edit file",
    };
    (title, body)
}

fn reasoning_fold(theme: &Theme, reasoning: &str) -> (String, String) {
    let pad = " ".repeat(BRANCH_INDENT);
    let head = theme.thought(&format!("{THOUGHT_ICON} Reasoning"));
    let short = format!("{pad}{head} {}", theme.dim(EXPAND_HINT));
    let mut full = vec![format!("{pad}{head}")];
    full.extend(
        reasoning
            .lines()
            .map(|line| format!("{pad}{}", theme.thought(line))),
    );
    (short, full.join("\n"))
}

fn todo_args(tasks: &[(&str, TodoStatus)]) -> Value {
    let todos = tasks
        .iter()
        .map(|(content, status)| {
            let status = match status {
                TodoStatus::Pending => "pending",
                TodoStatus::InProgress => "in_progress",
                TodoStatus::Completed => "completed",
            };
            object(&[("content", content), ("status", status)])
        })
        .collect();
    Value::Object(vec![("todos".to_string(), Value::Array(todos))])
}

fn object(fields: &[(&str, &str)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(key, value)| (key.to_string(), Value::String(value.to_string())))
            .collect(),
    )
}

fn words(text: &str) -> u64 {
    text.split_whitespace().count() as u64
}

#[cfg(test)]
mod tests {
    use super::{DENIED, Stop};
    use crate::script::{SCENARIOS, Step};
    use crate::sink;
    use ui::terminal::Mode;
    use ui::theme::strip;

    const BASH: &[Step] = &[Step::Call {
        name: "bash",
        args: r#"{"command":"cargo test"}"#,
        ok: true,
        result: "all green",
        ask: true,
    }];

    #[test]
    fn every_scenario_plays_to_the_end_when_permissions_are_bypassed() {
        for scenario in &SCENARIOS {
            let (mut session, sink) = sink::session();
            crate::app::lock(&session.ui).set_mode(Mode::Bypass);
            assert_eq!(session.turn(scenario.steps), Ok(Stop::Done));
            let shown = strip(&sink.text());
            assert!(!shown.contains(DENIED), "{}", scenario.name);
            assert!(session.used > crate::data::STARTING_CONTEXT);
        }
    }

    #[test]
    fn a_call_that_asks_is_denied_when_nobody_can_answer() {
        let (mut session, sink) = sink::session();
        assert_eq!(session.turn(BASH), Ok(Stop::Done));
        let shown = strip(&sink.text());
        assert!(shown.contains("bash(cargo test)"));
        assert!(shown.contains(DENIED));
        assert!(!shown.contains("all green"));
    }

    #[test]
    fn a_tool_allowed_once_for_the_project_runs_without_asking() {
        let (mut session, sink) = sink::session();
        crate::app::lock(&session.allowed).push("bash".to_string());
        assert_eq!(session.turn(BASH), Ok(Stop::Done));
        assert!(strip(&sink.text()).contains("all green"));
    }

    #[test]
    fn an_edit_shows_its_file_and_the_changed_lines() {
        let (mut session, sink) = sink::session();
        crate::app::lock(&session.ui).set_mode(Mode::AcceptEdits);
        let edit = &SCENARIOS[1];
        assert_eq!(session.turn(edit.steps), Ok(Stop::Done));
        let shown = strip(&sink.text());
        assert!(shown.contains("Update(crates/net/src/retry.rs)"));
        assert!(shown.contains("Updated crates/net/src/retry.rs +4 -1"));
    }
}
