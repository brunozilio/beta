use super::{DIALOG_CHROME, DIALOG_EDGES, DIALOG_MIN_ROWS, Screen, lock};
use sdk::front::Request;
use sdk::{Answer, Question};
use std::io::Write;
use ui::diffview;
use ui::terminal::{Terminal, Watched};
use ui::theme;

impl<W: Write> Screen<W> {
    pub(super) fn approval(&self, request: &Request) -> Result<Answer, String> {
        let asked = self.remote.approve(request);
        let answer = self.approval_here(request, asked);
        if let Some(id) = asked {
            self.remote.settle(id);
        }
        answer
    }

    fn approval_here(&self, request: &Request, asked: Option<u64>) -> Result<Answer, String> {
        let mut term = lock(&self.ui);
        if let Some(id) = asked.filter(|_| !term.interactive()) {
            drop(term);
            return Ok(self.remote.wait_answer(id));
        }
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
        let remote = &self.remote;
        let mut answered = || asked.is_some_and(|id| remote.answer(id).is_some());
        let picked = term.watch(title, &body, &choices, &mut answered)?;
        drop(term);
        Ok(match picked {
            Watched::Picked(0) => Answer::Yes,
            Watched::Picked(1) => Answer::Always,
            Watched::Changed => self.answered_on_phone(asked),
            _ => Answer::No,
        })
    }

    fn answered_on_phone(&self, asked: Option<u64>) -> Answer {
        let answer = asked
            .and_then(|id| self.remote.answer(id))
            .unwrap_or(Answer::No);
        let said = match answer {
            Answer::Yes => "Allowed on the phone.",
            Answer::Always => "Always allowed on the phone.",
            Answer::No => "Denied on the phone.",
        };
        let _ = self.notice(said);
        answer
    }

    pub(super) fn question(&self, question: &Question) -> Result<Option<Vec<String>>, String> {
        let asked = self.remote.ask(question);
        let mut term = lock(&self.ui);
        let answer = match asked {
            Some(id) if !term.interactive() => {
                drop(term);
                Ok(self.remote.wait_reply(id))
            }
            _ => {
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
                let remote = &self.remote;
                let mut replied = || asked.is_some_and(|id| remote.reply(id).is_some());
                let typed = term.ask(question.text, &labels, &hints, question.multi, &mut replied);
                drop(term);
                let phone = asked.and_then(|id| self.remote.reply(id));
                typed.map(|typed| phone.unwrap_or(typed))
            }
        };
        if let Some(id) = asked {
            self.remote.settle(id);
        }
        answer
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
