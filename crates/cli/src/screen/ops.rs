use super::agents;
use json::Value;
use std::io::Write;
use ui::diffview;
use ui::live::End;
use ui::terminal::{THINKING, Terminal};
use ui::theme::{self, BRANCH_INDENT, TodoLine};

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Welcome(Vec<String>),
    Print(String),
    Notice(String),
    Echo(String),
    Stream(String, bool),
    Call {
        name: String,
        args: Value,
        preview: Option<String>,
    },
    Result {
        name: String,
        ok: bool,
        text: String,
        diff: Option<String>,
    },
    Tokens(u64),
    Tasks(Vec<TodoLine>),
    Running(String),
    AgentStart {
        id: String,
        agent: String,
        label: String,
        prompt: Value,
    },
    AgentStep {
        id: String,
        step: String,
        tokens: u64,
    },
    AgentText {
        id: String,
        text: String,
    },
    AgentResult {
        id: String,
        ok: bool,
        text: String,
    },
    AgentDone {
        id: String,
        ok: bool,
        text: String,
        end: End,
    },
    BeginTurn,
    EndTurn,
    Clear,
}

impl Op {
    pub fn absorb(&mut self, next: &Op) -> bool {
        match (self, next) {
            (Op::Stream(text, thinking), Op::Stream(more, also)) if thinking == also => {
                text.push_str(more);
                true
            }
            (Op::Running(text), Op::Running(newer)) => {
                newer.clone_into(text);
                true
            }
            (Op::Tokens(count), Op::Tokens(more)) => {
                *count = count.saturating_add(*more);
                true
            }
            _ => false,
        }
    }
}

pub fn apply<W: Write>(term: &mut Terminal<W>, op: &Op) -> Result<(), String> {
    match op {
        Op::Welcome(lines) => welcome(term, lines),
        Op::Print(text) => term.print(text),
        Op::Notice(text) => notice(term, text),
        Op::Echo(text) => term.echo(text),
        Op::Stream(text, thinking) => term.stream(text, *thinking),
        Op::Call {
            name,
            args,
            preview,
        } => call(term, name, args, preview.as_deref()),
        Op::Result {
            name,
            ok,
            text,
            diff,
        } => result(term, name, *ok, text, diff.as_deref()),
        Op::Tokens(count) => {
            term.add_tokens(*count);
            Ok(())
        }
        Op::Tasks(tasks) => {
            term.set_tasks(tasks.clone());
            Ok(())
        }
        Op::Running(text) => term.running(text),
        Op::BeginTurn => term.begin_turn(),
        Op::EndTurn => term.end_turn(),
        Op::Clear => term.clear(),
        agent => agents::apply(term, agent),
    }
}

fn welcome<W: Write>(term: &mut Terminal<W>, lines: &[String]) -> Result<(), String> {
    let theme = *term.theme();
    term.print(&header(&theme, lines))
}

pub(crate) fn header(theme: &theme::Theme, lines: &[String]) -> String {
    let rest = lines.iter().map(|line| theme.dim(line));
    let shown: Vec<String> = [title(theme), String::new()]
        .into_iter()
        .chain(rest)
        .chain(std::iter::once(String::new()))
        .collect();
    shown.join("\n")
}

fn title(theme: &theme::Theme) -> String {
    format!(
        "{} {} {}",
        theme.accent(theme::STAR),
        theme.bold(sys::brand::name()),
        theme.dim(concat!("v", env!("CARGO_PKG_VERSION")))
    )
}

fn notice<W: Write>(term: &mut Terminal<W>, text: &str) -> Result<(), String> {
    let theme = *term.theme();
    let single = !text.contains('\n') && !text.contains('\x1b');
    let lines: Vec<String> = if single {
        vec![theme.dim(text)]
    } else {
        text.split('\n').map(str::to_string).collect()
    };
    term.attach(&theme::branch(&lines))
}

fn call<W: Write>(
    term: &mut Terminal<W>,
    name: &str,
    args: &Value,
    preview: Option<&str>,
) -> Result<(), String> {
    let theme = *term.theme();
    let columns = term.columns();
    term.set_label(name)?;
    let line = match preview {
        Some(diff) if diffview::target(diff).is_some() => {
            let label = diffview::call_label(&theme, diff).unwrap_or_default();
            let line = format!("{} {label}", theme.green(theme::BULLET));
            theme::hang(&line, columns).join("\n")
        }
        Some(script) => diffview::script_call(&theme, name, args, script, columns),
        None => theme::call_line(&theme, name, args, columns),
    };
    term.print_call(name, &line)
}

fn result<W: Write>(
    term: &mut Terminal<W>,
    name: &str,
    ok: bool,
    text: &str,
    diff: Option<&str>,
) -> Result<(), String> {
    let theme = *term.theme();
    let full = match diff.filter(|diff| ok && diffview::target(diff).is_some()) {
        Some(diff) => {
            let columns = term.columns().saturating_sub(BRANCH_INDENT);
            diffview::render(&theme, diff, columns).full(&theme)
        }
        None => {
            let columns = term.columns().saturating_sub(BRANCH_INDENT);
            let laid = diffview::json(&theme, text, columns).filter(|_| ok);
            laid.unwrap_or_else(|| theme::result_full(&theme, text, !ok))
        }
    };
    let full = theme::branch(&full);
    term.attach_result(name, &full, &full)?;
    term.set_label(THINKING)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_pieces_of_one_kind_join_and_a_new_kind_starts_its_own() {
        let mut op = Op::Stream("Hel".to_string(), false);
        assert!(op.absorb(&Op::Stream("lo".to_string(), false)));
        assert!(!op.absorb(&Op::Stream("hmm".to_string(), true)));
        assert_eq!(op, Op::Stream("Hello".to_string(), false));
        let mut tokens = Op::Tokens(3);
        assert!(tokens.absorb(&Op::Tokens(4)));
        assert_eq!(tokens, Op::Tokens(7));
        assert!(!Op::BeginTurn.absorb(&Op::BeginTurn));
    }

    #[test]
    fn the_welcome_title_names_the_program_and_its_version() {
        let shown = title(&theme::Theme::new(theme::Level::Plain));
        let expected = format!(
            "{} {} v{}",
            theme::STAR,
            sys::brand::name(),
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(shown, expected);
    }

    #[test]
    fn blank_lines_part_the_folder_from_the_title_and_close_the_welcome() {
        let plain = theme::Theme::new(theme::Level::Plain);
        let shown = header(&plain, &["  /work".to_string()]);
        let rows: Vec<&str> = shown.split('\n').collect();
        assert_eq!(rows[1..], ["", "  /work", ""]);
    }
}
