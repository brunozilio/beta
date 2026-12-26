use crate::accounts::variable;
use crate::events::Folded;
use crate::flow::Flow;
use crate::images;
use crate::interrupted::asked_by;
use crate::leading::{Led, built};
use crate::reading;
use crate::runner::{Live, Runner, Turn};
use crate::serving::{MODEL, NEEDS, NO_MODEL};
use crate::value::object;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

impl Runner {
    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn renewed(&self, whose: impl Fn(&str) -> bool) {
        for (id, live) in self.live().iter_mut() {
            live.outdated = live.outdated || whose(id);
        }
    }

    pub(crate) fn spawn(
        self: &Arc<Self>,
        id: &str,
        turn: &Turn,
        waits: bool,
    ) -> Result<(), String> {
        let card = self.store.get(id).ok_or("no such task")?;
        let by = self.person(id);
        let mut command = self.programs.command(&self.program.to_string_lossy());
        command
            .args(["-p", &turn.prompt])
            .args(["--output-format", "jsonl", "--input-format", "jsonl"])
            .args(["--permission-mode", &turn.mode])
            .current_dir(card.text("worktree"))
            .env(toolbox::tasks::variable(), id);
        let session = card.text("session");
        if !session.is_empty() {
            command.args(["--resume", session]);
        }
        if !turn.effort.is_empty() {
            command.args(["--effort", &turn.effort]);
        }
        command.arg("--trust-workspace");
        command.args(["--by", &object(by.by()).to_json()]);
        if !turn.model.is_empty() {
            command.args(["--model", &turn.model]);
        }
        for setting in &turn.tiers {
            command.args(["--setting", setting]);
        }
        let lent = self.heed().map_or(Ok(None), |heed| heed.person(id))?;
        command.envs(lent.map(|lent| (variable(), lent)));
        let started = reading::started(command)?;
        let number = self.counter.fetch_add(1, Ordering::SeqCst);
        let lines = waits.then(|| turn.prompt.clone());
        let live = Live {
            number,
            input: Some(started.input.clone()),
            pid: started.child.id(),
            folded: Folded::default(),
            waiting: usize::from(waits),
            idle: None,
            model: turn.model.clone(),
            effort: turn.effort.clone(),
            tiers: turn.tiers.clone(),
            chosen: None,
            console: false,
            outdated: false,
            lines: lines.into_iter().collect(),
            carrying: None,
        };
        self.live().insert(id.to_string(), live);
        let now = self.person(id);
        if now != by {
            self.introduced(id, &now);
        }
        let (runner, id) = (Arc::clone(self), id.to_string());
        thread::spawn(move || reading::read(&runner, (&id, number), started));
        Ok(())
    }
}

impl Flow {
    pub(crate) fn turn(&self, id: &str, prompt: String, images: &[String]) -> Result<(), String> {
        let card = self.card(id)?;
        if !matches!(card.text("column"), "backlog" | "planning") {
            self.unprototyped(id);
        }
        let opening = match card.text("session").is_empty() {
            true => images::names(&card.0),
            false => Vec::new(),
        };
        let images = images::sent((&self.data, id), &[&opening, images].concat())?;
        let mode = self.mode(&card);
        let led = Led::of(&card, built(&card));
        if led.model.is_empty() {
            self.store.edit(id, |card| card.say(NEEDS, MODEL));
            return Err(NO_MODEL.to_string());
        }
        let turn = Turn {
            prompt,
            mode: mode.to_string(),
            effort: led.effort,
            model: led.model,
            tiers: led.tiers,
            images,
        };
        let by = self.runner.person(id);
        self.store.edit(id, |card| asked_by(card, &by));
        self.signed(&card)?;
        self.runner.send(id, &turn)
    }
}
