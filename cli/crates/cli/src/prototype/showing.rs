use super::patching::{SCRIPT, patch};
use json::Value;
use local::capture::{Shot, blank, unanswered};
use local::sandbox::Sandbox;
use sdk::ports::{Output, Shell, Watch};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use toolbox::prototype::{CHANGES, Choice, address, mixes, opened, told};

const PAUSE: Duration = Duration::from_millis(700);
const BLANKS: usize = 3;
const TAIL: usize = 3_000;
const PATCHING: u64 = 60_000;

pub struct Asked {
    pub install: String,
    pub serve: String,
    pub port: u16,
    pub path: String,
    pub size: (usize, usize),
    pub decisions: Vec<Choice>,
}

pub struct Stage<'a> {
    pub shell: &'a dyn Shell,
    pub draft: &'a Sandbox,
    pub cancelled: &'a (dyn Fn() -> bool + Sync),
    pub tree: &'a Path,
    pub copy: &'a Path,
    pub switch: &'a str,
    pub until: Instant,
}

pub struct Taken {
    pub shots: Vec<Vec<u8>>,
    pub patch: Vec<u8>,
}

pub fn asked(given: &Value) -> Result<Asked, String> {
    let text = |name: &str| given.get(name).and_then(Value::as_str).unwrap_or("").trim();
    let port = given.get("port").and_then(Value::as_f64).unwrap_or(0.0);
    let asked = Asked {
        install: text("install").to_string(),
        serve: text("serve").to_string(),
        port: u16::try_from(port as u64).unwrap_or(0),
        path: text("path").to_string(),
        size: toolbox::prototype::size(given)?,
        decisions: toolbox::prototype::decisions(given)?,
    };
    if asked.serve.is_empty() {
        return Err("serve is the command that serves the front end in the copy".to_string());
    }
    asked.shot("prototype", &[0; 3]).checked()?;
    Ok(asked)
}

impl Asked {
    fn shot(&self, switch: &str, mix: &[usize]) -> Shot {
        let address = address(&self.decisions, mix);
        Shot {
            port: self.port,
            path: opened(&self.path, (switch, &address)),
            width: self.size.0 as u32,
            height: self.size.1 as u32,
        }
    }
}

fn tail(text: &str) -> String {
    let text = text.trim();
    let skipped = text.chars().count().saturating_sub(TAIL);
    text.chars().skip(skipped).collect()
}

fn logged(why: &str, log: &str) -> String {
    match tail(log) {
        log if log.is_empty() => why.to_string(),
        log => format!("{why}\nThe end of what it printed:\n{log}"),
    }
}

impl Stage<'_> {
    fn left(&self) -> u64 {
        let left = self.until.saturating_duration_since(Instant::now());
        left.as_millis() as u64
    }

    fn over(&self) -> bool {
        (self.cancelled)() || self.left() == 0
    }

    fn ran(
        &self,
        command: &str,
        (most, env): (u64, &[(&str, &str)]),
        stop: &dyn Fn() -> bool,
    ) -> Result<Output, String> {
        let mark = toolbox::tasks::draft();
        let env = [&[(mark.as_str(), "1")], env].concat();
        let watch = Watch {
            stop,
            printed: &|_| {},
        };
        let folder = self.copy.to_string_lossy();
        self.shell
            .run_watched(command, &folder, most.min(self.left()), &env, &watch)
    }

    fn installed(&self, asked: &Asked) -> Result<(), String> {
        if asked.install.is_empty() {
            return Ok(());
        }
        let ran = self.ran(&asked.install, (u64::MAX, &[]), self.cancelled)?;
        match ran.status {
            0 => Ok(()),
            status => Err(logged(
                &format!("the install command ended with status {status}."),
                &ran.text,
            )),
        }
    }

    fn patched(&self) -> Result<Vec<u8>, String> {
        let file = self.copy.with_file_name(CHANGES);
        let (tree, out) = (self.tree.to_string_lossy(), file.to_string_lossy());
        let env: [(&str, &str); 3] = [("TREE", &tree), ("OUT", &out), ("SWITCH", self.switch)];
        let ran = self.ran(SCRIPT, (PATCHING, &env), self.cancelled)?;
        if ran.status != 0 {
            return Err(logged(
                "what the prototype changed could not be read.",
                &ran.text,
            ));
        }
        patch(&file)
    }

    fn first(&self, shot: &Shot, ended: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
        let mut blanks = 0;
        loop {
            if ended() {
                return Err("the serve command ended before the pictures were taken.".to_string());
            }
            let why = match self.draft.captured(shot, &|| self.over()) {
                Ok(picture) => return Ok(picture),
                Err(why) => why,
            };
            blanks += usize::from(blank(&why));
            let waits = unanswered(&why) || (blank(&why) && blanks < BLANKS);
            if !waits || self.over() {
                return Err(why);
            }
            thread::sleep(PAUSE);
        }
    }

    fn captured(&self, asked: &Asked, ended: &dyn Fn() -> bool) -> Result<Vec<Vec<u8>>, String> {
        let mixes = mixes(&asked.decisions);
        let mut shots: Vec<Vec<u8>> = Vec::new();
        for (at, mix) in mixes.iter().enumerate() {
            let shot = asked.shot(self.switch, mix);
            let named = told(&asked.decisions, mix);
            let taken = match at {
                0 => self.first(&shot, ended),
                _ => self.draft.captured(&shot, &|| self.over()),
            };
            let taken = taken.map_err(|why| format!("{named}: {why}"))?;
            if let Some(same) = shots.iter().position(|each| *each == taken) {
                let other = mixes
                    .get(same)
                    .map_or(String::new(), |mix| told(&asked.decisions, mix));
                return Err(format!(
                    "the picture of ({named}) is the same as the one of ({other}): the screen does not read {} from its address, or shows an error in both",
                    self.switch
                ));
            }
            shots.push(taken);
        }
        Ok(shots)
    }

    fn served(&self, asked: &Asked) -> Result<Vec<Vec<u8>>, String> {
        let stop = AtomicBool::new(false);
        let (shots, log) = thread::scope(|scope| {
            let stopped = || stop.load(Ordering::SeqCst);
            let serving = scope.spawn(move || {
                self.ran(&asked.serve, (u64::MAX, &[]), &stopped)
                    .map_or_else(|why| why, |ran| ran.text)
            });
            let shots = self.captured(asked, &|| serving.is_finished());
            stop.store(true, Ordering::SeqCst);
            (shots, serving.join().unwrap_or_default())
        });
        shots.map_err(|why| logged(&why, &log))
    }

    pub fn taken(&self, asked: &Asked) -> Result<Taken, String> {
        self.installed(asked)?;
        let patch = self.patched()?;
        let shots = self.served(asked)?;
        Ok(Taken { shots, patch })
    }
}

#[cfg(test)]
mod tests;
