use crate::accounts::variable;
use crate::dialogs::message;
use crate::flow::Flow;
use crate::opinion::Reading;
use crate::opinion::entire::Unread;
use crate::reading::{followed, started};
use crate::showing::RETRY;
use crate::speaking;
use crate::tiers::{self, REVIEW};
use crate::value::{object, said, string, text};
use json::Value;
use std::process::Command;
use std::time::Duration;

const AGENT: &str = "quality_reviewer";
const ANSWER: &str = "answer_after";
const MODE: &str = "plan";
const READS: Duration = Duration::from_secs(10 * 60);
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

    fn answer(&self, last: &str) -> Result<String, Unread> {
        if !self.error.is_empty() {
            let mut unread = Unread::from(self.error.clone());
            unread.passing = self.error == self.retried;
            return Err(unread);
        }
        match &self.result {
            Some(result) => Ok(text(result, "text").to_string()),
            None => Err(fatal(last).unwrap_or(SILENT).to_string().into()),
        }
    }
}

impl Flow {
    fn reader(&self, id: &str, reading: &Reading) -> Result<Command, String> {
        let card = self.card(id)?;
        let program = self.runner.program().to_string_lossy();
        let mut command = self.programs.command(&program);
        command
            .args(["-p", "", "--agent", AGENT])
            .args(["--output-format", "jsonl", "--input-format", "jsonl"])
            .args(["--permission-mode", MODE])
            .args(["--model", &reading.model])
            .args(["--setting", &format!("{ANSWER}={}", READS.as_secs())])
            .args(["--by", &object(reading.by.by()).to_json()])
            .current_dir(card.text("worktree"));
        let effort = card.0.get("tiers");
        let effort = effort.map_or("", |own| tiers::part(own, REVIEW, "effort"));
        let mut settings = tiers::settings(REVIEW, (&reading.model, effort));
        settings.extend(speaking::setting(&card));
        command.args(settings.iter().flat_map(|setting| ["--setting", setting]));
        let lent = self.lent_for(id)?;
        command.envs(lent.map(|lent| (variable(), lent)));
        Ok(command)
    }

    pub(super) fn read(
        &self,
        id: &str,
        reading: &Reading,
        words: Result<String, String>,
    ) -> (Result<String, Unread>, Option<Value>) {
        let asked = || {
            let words = words?;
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
