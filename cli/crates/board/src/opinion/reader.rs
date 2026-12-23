use crate::accounts::variable;
use crate::dialogs::message;
use crate::flow::Flow;
use crate::opinion::Reading;
use crate::opinion::again::Missed;
use crate::opinion::prompts::asking;
use crate::reading::{followed, started};
use crate::showing::RETRY;
use crate::speaking;
use crate::value::{object, said, string, text};
use json::Value;
use std::process::Command;

const AGENT: &str = "quality_reviewer";
const MODEL: &str = "review_model";
const MODE: &str = "plan";
const SILENT: &str = "that model gave no answer; ask again or choose another model";

fn fatal(last: &str) -> Option<&str> {
    let line = last.lines().rev().find(|line| !line.trim().is_empty())?;
    let (head, why) = line.split_once(": ")?;
    (head.split_whitespace().count() == 1).then_some(why)
}

fn retried(note: &str) -> Option<String> {
    words::fits(RETRY, note)?.into_iter().next()
}

#[derive(Default)]
struct Heard {
    result: Option<Value>,
    error: String,
    retried: String,
}

impl Heard {
    fn take(&mut self, event: &Value) {
        match text(event, "type") {
            "result" => self.result = Some(event.clone()),
            "error" => self.error = said(event.get("text")),
            "note" => {
                if let Some(refusal) = retried(text(event, "text")) {
                    self.retried = refusal;
                }
            }
            _ => {}
        }
    }

    fn answer(&self, last: &str) -> Result<String, Missed> {
        if !self.error.is_empty() {
            let (why, passing) = (self.error.clone(), self.error == self.retried);
            return Err(Missed { why, passing });
        }
        match &self.result {
            Some(result) => Ok(text(result, "text").to_string()),
            None => Err(fatal(last).unwrap_or(SILENT).to_string().into()),
        }
    }
}

impl Flow {
    fn reader(&self, id: &str, reading: &Reading) -> Result<Command, String> {
        let program = self.runner.program().to_string_lossy();
        let mut command = self.programs.command(&program);
        command
            .args(["-p", "", "--agent", AGENT])
            .args(["--output-format", "jsonl", "--input-format", "jsonl"])
            .args(["--permission-mode", MODE])
            .args(["--model", &reading.model])
            .args(["--setting", &format!("{MODEL}={}", reading.model)])
            .args(["--by", &object(reading.by.by()).to_json()])
            .current_dir(self.card(id)?.text("worktree"));
        let spoken = speaking::setting(&self.card(id)?);
        let spoken = spoken.iter().flat_map(|setting| ["--setting", setting]);
        command.args(spoken);
        let lent = self.lent_for(id)?;
        command.envs(lent.map(|lent| (variable(), lent)));
        Ok(command)
    }

    pub(super) fn read(
        &self,
        id: &str,
        reading: &Reading,
    ) -> (Result<String, Missed>, Option<Value>) {
        let asked = || {
            let shown = (reading.text.as_str(), reading.skipped.as_slice());
            let words = asking(&self.card(id)?, shown, &self.random.uuid());
            Ok::<_, String>((started(self.reader(id, reading)?)?, words))
        };
        let (started, words) = match asked() {
            Ok(asked) => asked,
            Err(why) => return (Err(why.into()), None),
        };
        let line = vec![("type", string("message")), ("text", string(words))];
        let _ = started.input.send(message(line));
        let pid = started.child.id();
        let open = self.readers.began(id, &reading.id, pid);
        if !open || !self.reads(id, &reading.id) {
            self.runner.signal(pid);
        }
        let mut heard = Heard::default();
        let last = followed(started, |event| heard.take(event));
        self.readers.ended(id, &reading.id);
        (heard.answer(&last), heard.result)
    }
}
