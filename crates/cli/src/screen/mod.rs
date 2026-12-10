pub mod panel;

use json::Value;
use sdk::front::Request;
use sdk::ports::Browser;
use sdk::{Answer, Front, Question, Show, Task};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use ui::diffview;
use ui::terminal::{THINKING, Terminal};
use ui::theme::{self, BRANCH_INDENT, TodoLine, TodoStatus};

const AGENT_TOOL: &str = "agent";
const REPORT_HINT: &str = "(click or ctrl+o to read the report)";
const DIALOG_EDGES: usize = 5;
const DIALOG_CHROME: usize = 9;
const DIALOG_MIN_ROWS: usize = 6;

pub type Ui<W> = Arc<Mutex<Terminal<W>>>;

pub fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct Screen<W: Write> {
    ui: Ui<W>,
    cancel: AtomicBool,
    passing: Mutex<Option<usize>>,
}

impl<W: Write> Screen<W> {
    pub fn new(ui: Ui<W>) -> Self {
        Screen {
            ui,
            cancel: AtomicBool::new(false),
            passing: Mutex::new(None),
        }
    }

    pub fn cancel(&self, cancelled: bool) {
        self.cancel.store(cancelled, Ordering::SeqCst);
    }

    pub fn notice(&self, text: &str) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let single = !text.contains('\n') && !text.contains('\x1b');
        let lines: Vec<String> = if single {
            vec![theme.dim(text)]
        } else {
            text.split('\n').map(str::to_string).collect()
        };
        term.attach(&theme::branch(&theme, &lines))
    }

    pub fn brief(&self, text: &str) -> Result<(), String> {
        lock(&self.ui).flash(text)
    }

    pub fn notice_for_now(&self, text: &str) -> Result<(), String> {
        let at = lock(&self.ui).mark();
        lock(&self.passing).get_or_insert(at);
        self.notice(text)
    }

    pub fn withdraw(&self) -> Result<(), String> {
        match lock(&self.passing).take() {
            Some(at) => lock(&self.ui).retract(at),
            None => Ok(()),
        }
    }

    fn call(&self, name: &str, args: &Value, preview: Option<&str>) -> Result<(), String> {
        let mut term = lock(&self.ui);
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
        term.print_call(name, &line)
    }

    fn result(&self, name: &str, ok: bool, text: &str, diff: Option<&str>) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let (short, full) = match diff.filter(|_| ok) {
            Some(diff) => {
                let columns = term.columns().saturating_sub(BRANCH_INDENT);
                diffview::render(&theme, diff, columns).folded(&theme)
            }
            None => (
                theme::result_preview(&theme, text, !ok, term.columns()),
                theme::result_full(&theme, text, !ok),
            ),
        };
        let (short, full) = (theme::branch(&theme, &short), theme::branch(&theme, &full));
        term.attach_result(name, &short, &full)?;
        term.set_label(THINKING)
    }

    fn tasks(&self, tasks: &[(String, Task)]) {
        let line = |(content, task): &(String, Task)| TodoLine {
            content: content.clone(),
            status: match task {
                Task::Pending => TodoStatus::Pending,
                Task::Running => TodoStatus::InProgress,
                Task::Finished => TodoStatus::Completed,
            },
        };
        lock(&self.ui).set_tasks(tasks.iter().map(line).collect());
    }

    fn agent_start(&self, agent: &str, label: &str, args: &Value) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let columns = term.columns();
        term.agent_start(label)?;
        term.set_label(label)?;
        let prompt = args.get("prompt").cloned().unwrap_or(Value::Null);
        let shown = Value::Object(vec![
            ("description".to_string(), Value::String(label.to_string())),
            ("prompt".to_string(), prompt),
        ]);
        term.print_call(
            &agent_key(label),
            &theme::call_line(&theme, agent, &shown, columns),
        )
    }

    fn agent_step(&self, label: &str, step: &str, tokens: u64) -> Result<(), String> {
        let mut term = lock(&self.ui);
        term.agent_step(label, step)?;
        term.agent_tokens(label, tokens);
        Ok(())
    }

    fn agent_done(&self, label: &str, ok: bool, text: &str) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let mut full = theme::result_full(&theme, text, !ok);
        let short = match term.agent_done(label) {
            Some(done) => {
                full.insert(0, done.clone());
                vec![done, theme.dim(REPORT_HINT)]
            }
            None => theme::result_preview(&theme, text, !ok, term.columns()),
        };
        let (short, full) = (theme::branch(&theme, &short), theme::branch(&theme, &full));
        term.attach_result(&agent_key(label), &short, &full)?;
        term.set_label(THINKING)
    }

    fn shown(&self, event: &Show) -> Result<(), String> {
        match event {
            Show::Text(piece) => lock(&self.ui).stream(piece, false),
            Show::Thinking(piece) => lock(&self.ui).stream(piece, true),
            Show::Call { name, .. } | Show::Result { name, .. } if *name == AGENT_TOOL => Ok(()),
            Show::Call {
                name,
                args,
                preview,
            } => self.call(name, args, *preview),
            Show::Result {
                name,
                ok,
                text,
                preview,
            } => self.result(name, *ok, text, *preview),
            Show::Usage { output, .. } => {
                lock(&self.ui).add_tokens(*output);
                Ok(())
            }
            Show::Note(text) => self.notice(text),
            Show::Tasks(tasks) => {
                self.tasks(tasks);
                Ok(())
            }
            Show::AgentStart { agent, label, args } => self.agent_start(agent, label, args),
            Show::AgentStep {
                label,
                step,
                tokens,
            } => self.agent_step(label, step, *tokens),
            Show::AgentDone { label, ok, text } => self.agent_done(label, *ok, text),
        }
    }

    fn approval(&self, request: &Request) -> Result<Answer, String> {
        let mut term = lock(&self.ui);
        let always = format!("Always allow {} in this session", request.tool);
        let choices = ["Yes", always.as_str(), "No"];
        let (title, body) = match request.preview {
            Some(diff) => diff_prompt(&term, diff, choices.len()),
            None => {
                let columns = term.columns().saturating_sub(DIALOG_EDGES);
                let body = theme::call_fields(term.theme(), request.tool, request.args, columns);
                ("Allow this tool call?", body)
            }
        };
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        Ok(match term.choose(title, &body, &choices)? {
            Some(0) => Answer::Yes,
            Some(1) => Answer::Always,
            _ => Answer::No,
        })
    }

    fn settle<T>(&self, result: Result<T, String>, fallback: T) -> T {
        result.unwrap_or_else(|_| {
            self.cancel(true);
            fallback
        })
    }
}

fn diff_prompt<W: Write>(
    term: &Terminal<W>,
    diff: &str,
    choices: usize,
) -> (&'static str, Vec<String>) {
    let theme = term.theme();
    let view = diffview::render(theme, diff, term.columns().saturating_sub(DIALOG_EDGES));
    let room = term.rows().saturating_sub(DIALOG_CHROME + choices);
    let mut body = view.capped(theme, room.max(DIALOG_MIN_ROWS), Vec::new(), "");
    body.push(String::new());
    body.push(view.question());
    let title = if view.created {
        "Create file"
    } else {
        "Edit file"
    };
    (title, body)
}

impl<W: Write + Send> Front for Screen<W> {
    fn show(&self, event: &Show) {
        let shown = self.shown(event);
        self.settle(shown, ());
    }

    fn approve(&self, request: &Request) -> Answer {
        let answer = self.approval(request);
        self.settle(answer, Answer::No)
    }

    fn ask(&self, question: &Question) -> Option<Vec<String>> {
        let labels: Vec<&str> = question
            .choices
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        let hints: Vec<&str> = question
            .choices
            .iter()
            .map(|(_, hint)| hint.as_str())
            .collect();
        let answer = lock(&self.ui).ask(question.text, &labels, &hints, question.multi);
        self.settle(answer, None)
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

pub struct Announced<'a, W: Write> {
    pub real: &'a dyn Browser,
    pub screen: &'a Screen<W>,
}

impl<W: Write + Send> Browser for Announced<'_, W> {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        let code = code
            .map(|code| format!("\nEnter this code there: {code}"))
            .unwrap_or_default();
        let link = lock(&self.screen.ui).theme().link(url);
        self.screen
            .notice_for_now(&format!("Opening the browser to sign in:\n{link}{code}"))?;
        self.real.open(url, None)
    }
}

fn agent_key(label: &str) -> String {
    format!("{AGENT_TOOL}:{label}")
}
