use crate::archive::end;
use crate::frames::{CLOSED, ENDED, INPUT, LOST, OUTPUT, REFUSED, read, send};
use crate::laying::bringing::brought;
use crate::laying::kept::{Kept, Shelf};
use crate::laying::{Listed, Place, shown};
use crate::relay::{dial, random};
use crate::scripts::{LARGE, STALE, STATE, brings, lays};
use crate::spec::Spec;
use local::sandbox::Posture;
use local::timing::ENDS;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

mod beginning;
mod packing;

use beginning::{Beginning, telling};
use packing::{GONE, Staged, headed, last, packed};

const PIECE: usize = 64 * 1024;
const MOST: u64 = 20 * 1024 * 1024;
const RUN: &str = "exec 2>&1; eval \"$1\"";
const BRINGS: &str = "eval \"$1\"";

pub struct Errand {
    pub home: PathBuf,
    pub worker: String,
    pub name: String,
    pub root: PathBuf,
    pub brought: Vec<PathBuf>,
    pub spec: Spec,
}

enum Stop {
    Lost,
    Failed(String),
}

type Done<T> = Result<T, Stop>;

fn failed(error: io::Error) -> Stop {
    Stop::Failed(format!("cannot prepare the files for the worker: {error}"))
}

fn relayed(
    mut source: impl Read + Send + 'static,
    mut to: std::net::TcpStream,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut piece = vec![0u8; PIECE];
        while let Ok(count @ 1..) = source.read(&mut piece) {
            let bytes = piece.get(..count).unwrap_or_default();
            if send(&mut to, INPUT, bytes).is_err() {
                return;
            }
        }
        let _ = send(&mut to, CLOSED, &[]);
    })
}

impl Errand {
    fn file(&self) -> PathBuf {
        let folder = self.home.join(toolbox::tasks::BOARD).join("placed");
        folder.join(format!("{}.{}", self.spec.task, self.worker))
    }

    fn carried(
        &self,
        spec: &Spec,
        input: impl Read + Send + 'static,
        output: &mut impl Write,
    ) -> Done<i32> {
        let mut socket = dial(&self.home, &self.worker, spec).map_err(|_| Stop::Lost)?;
        let writing = socket.try_clone().map_err(failed)?;
        relayed(input, writing);
        loop {
            match read(&mut socket) {
                Ok((OUTPUT, bytes)) => {
                    let written = output.write_all(&bytes);
                    written.and_then(|()| output.flush()).map_err(failed)?;
                }
                Ok((ENDED, status)) => {
                    let status: Option<[u8; 4]> = status.try_into().ok();
                    return Ok(status.map_or(-1, i32::from_be_bytes));
                }
                Ok((REFUSED, why)) => {
                    return Err(Stop::Failed(String::from_utf8_lossy(&why).into_owned()));
                }
                Ok((LOST, _)) | Err(_) => return Err(Stop::Lost),
                Ok(_) => {}
            }
        }
    }

    fn syncing(&self, place: &Place, script: String, more: Vec<(&str, String)>) -> Spec {
        let trees: Vec<String> = place.trees.iter().map(|each| shown(each)).collect();
        let mut env = vec![
            ("TREES", trees.join("\n")),
            ("LOOSE", place.loose().map(shown).unwrap_or_default()),
            ("GITS", place.gits().join("\n")),
            ("FOLDERS", place.folders().join("\n")),
            (
                "PROTOTYPE",
                place
                    .prototype()
                    .map_or_else(String::new, |each| shown(&each)),
            ),
        ];
        env.extend(more);
        let env = env.into_iter();
        Spec {
            folder: STATE.to_string(),
            script: RUN.to_string(),
            command: script,
            env: env.map(|(name, value)| (name.to_string(), value)).collect(),
            posture: Posture::Open,
            shot: None,
            folders: place.folders(),
            ..self.spec.clone()
        }
    }

    fn laid(&self, place: &Place, shelf: &Shelf, whole: bool) -> Done<()> {
        let mut kept = shelf.read();
        let fresh = whole || kept.generation.is_empty();
        if fresh {
            kept = Kept::default();
        }
        let now = place.listed().map_err(Stop::Failed)?;
        let changed = |(name, meta): &(&String, _)| kept.files.get(*name) != Some(*meta);
        let sent: Vec<&String> = now.iter().filter(changed).map(|(name, _)| name).collect();
        let gone = kept.files.keys().filter(|name| !now.contains_key(*name));
        let gone: Vec<&String> = gone.collect();
        if !fresh && sent.is_empty() && gone.is_empty() {
            return Ok(());
        }
        let generation = match fresh {
            true => random().map_err(Stop::Failed)?,
            false => kept.generation.clone(),
        };
        let staged = Staged::new(&self.file()).map_err(failed)?;
        let head = io::Cursor::new(headed((&sent, &gone)));
        let mut tar = match sent.is_empty() {
            true => None,
            false => Some(packed(&staged, &sent).map_err(failed)?),
        };
        let archive = tar.as_mut().and_then(|tar| tar.stdout.take());
        let archive: Box<dyn Read + Send> = match archive {
            Some(archive) => Box::new(head.chain(archive)),
            None => Box::new(head.chain(io::Cursor::new(end()))),
        };
        let spec = self.syncing(
            place,
            lays(),
            vec![
                ("COMMIT", u8::from(kept.brought).to_string()),
                ("FRESH", u8::from(fresh).to_string()),
                ("GENERATION", generation.clone()),
            ],
        );
        let mut said = Vec::new();
        let status = self.carried(&spec, archive, &mut said);
        if let Some(mut tar) = tar {
            let _ = tar.kill();
            let _ = tar.wait();
        }
        match status? {
            0 => shelf
                .write(&Kept {
                    generation,
                    brought: false,
                    files: now,
                })
                .map_err(Stop::Failed),
            STALE if !fresh => self.laid(place, shelf, true),
            _ => Err(Stop::Failed(format!(
                "the files could not reach {} ({}); check that its disk has room and that the sandbox image has git and GNU tar",
                self.name,
                last(&said)
            ))),
        }
    }

    fn brings(&self, place: &Place, shelf: &Shelf) -> Done<()> {
        let mut kept = shelf.read();
        let staged = Staged::new(&self.file()).map_err(failed)?;
        let mut tar = Command::new("tar")
            .args(["-xf", "-", "-C"])
            .arg(&staged.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let mut into = tar.stdin.take().ok_or(Stop::Lost)?;
        let most = (self.spec.posture == Posture::Draft).then_some(MOST);
        let more = vec![
            ("COMMIT", u8::from(kept.brought).to_string()),
            ("GENERATION", kept.generation.clone()),
            (
                "MOST",
                most.map_or_else(String::new, |most| most.to_string()),
            ),
        ];
        let mut spec = self.syncing(place, brings(), more);
        spec.script = BRINGS.to_string();
        let status = self.carried(&spec, io::empty(), &mut into);
        drop(into);
        let whole = tar.wait().is_ok_and(|status| status.success());
        let status = status?;
        if status == LARGE {
            return Err(Stop::Failed(format!(
                "the prototype changed more than {} MB of files that its .gitignore does not name, so they stayed on {}; name what is installed or built there and run the command again",
                MOST / 1024 / 1024,
                self.name
            )));
        }
        if status != 0 || !whole {
            return Err(Stop::Failed(format!(
                "what the command changed on {} could not be brought back",
                self.name
            )));
        }
        let gone = fs::read_to_string(staged.0.join(GONE)).unwrap_or_default();
        let mut files: Listed = std::mem::take(&mut kept.files);
        brought(place, &staged.0, (&mut files, &gone));
        let kept = Kept {
            brought: true,
            files,
            ..kept
        };
        shelf.write(&kept).map_err(Stop::Failed)
    }

    fn done(&self, marks: &dyn Fn(u8)) -> Done<i32> {
        let place = Place::of(&self.root, self.brought.clone());
        let file = self.file();
        let own = match self.spec.posture {
            Posture::Draft => Place::of(&self.root, Vec::new()).folders(),
            _ => place.folders(),
        };
        let spec = Spec {
            folders: own,
            ..self.spec.clone()
        };
        let errand = Errand {
            home: self.home.clone(),
            worker: self.worker.clone(),
            name: self.name.clone(),
            root: self.root.clone(),
            brought: self.brought.clone(),
            spec,
        };
        if errand.spec.shot.is_some() {
            return errand.carried(&errand.spec, io::empty(), &mut io::stdout());
        }
        errand.laid(&place, &Shelf::open(&file).map_err(Stop::Failed)?, false)?;
        let spec = Spec {
            script: telling(&errand.spec.script),
            ..errand.spec.clone()
        };
        let mut output = Beginning::of(io::stdout(), marks);
        let status = errand.carried(&spec, io::stdin(), &mut output)?;
        marks(ENDS);
        if self.spec.posture != Posture::Frozen {
            errand.brings(&place, &Shelf::open(&file).map_err(Stop::Failed)?)?;
        }
        Ok(status)
    }

    pub fn run(&self) -> i32 {
        let told = |text: &str| {
            let _ = writeln!(io::stdout(), "{text}");
            1
        };
        let marks = |mark: u8| {
            let _ = io::stderr().write_all(&[mark]);
        };
        match self.done(&marks) {
            Ok(status) => status,
            Err(Stop::Failed(why)) => told(&why),
            Err(Stop::Lost) => {
                if let Ok(shelf) = Shelf::open(&self.file()) {
                    shelf.forget();
                }
                told(&format!(
                    "The connection to {}, the worker that ran this command, was lost before the command ended, and what it changed was not kept. The files are as they were before it. Check whether it had an effect outside the files, then run it again: it will run where the task is now.",
                    self.name
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests;
