use super::houses::Houses;
use super::line::Line;
use crate::spec::Spec;
use crate::value::{figure, holds, object, string, text};
use encoding::base64::decode;
use json::Value;
use local::capture;
use local::sandbox::inside;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

const PIECE: usize = 64 * 1024;
const PIECES: usize = 64;
const MOST: usize = 2 * 1024 * 1024;
const GATHER: Duration = Duration::from_millis(40);
const LOOK: Duration = Duration::from_millis(100);
const FAILED: i32 = 125;

type Ending = Box<dyn Fn() + Send>;

#[derive(Default)]
pub struct Running {
    stopped: AtomicBool,
    ending: Mutex<Option<Ending>>,
}

fn fed(line: &Line, run: &str, mut input: ChildStdin) {
    let mut from = 0;
    loop {
        let asked = object(vec![("run", string(run)), ("from", figure(from))]);
        let Some(told) = line.insist("in", &asked) else {
            return;
        };
        let bytes = decode(&text(&told, "data")).unwrap_or_default();
        if input
            .write_all(&bytes)
            .and_then(|()| input.flush())
            .is_err()
        {
            return;
        }
        from += bytes.len() as u64;
        if holds(&told, "over") {
            return;
        }
    }
}

fn gathered(pieces: &Receiver<Vec<u8>>, first: Vec<u8>) -> Vec<u8> {
    let mut all = first;
    while all.len() < MOST {
        match pieces.recv_timeout(GATHER) {
            Ok(more) => all.extend(more),
            Err(_) => break,
        }
    }
    all
}

fn heard(output: &mut impl Read, sender: &SyncSender<Vec<u8>>) {
    let mut piece = vec![0u8; PIECE];
    while let Ok(count @ 1..) = output.read(&mut piece) {
        let bytes = piece.get(..count).unwrap_or_default().to_vec();
        if sender.send(bytes).is_err() {
            return;
        }
    }
}

impl Running {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let ending = self.ending.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(end) = ending.as_ref() {
            end();
        }
    }

    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    fn began(&self, (houses, run): (&Houses, &str), spec: &Spec) -> Result<Child, String> {
        let container = houses.house(spec)?;
        if let Some(shot) = &spec.shot {
            capture::ready(&houses.runtime, &|| self.stopped())?;
            let mark = format!("{}={}", houses.label, spec.task);
            let place = (houses.runtime.as_str(), container.as_str());
            let (line, once) = capture::command(place, (&spec.user, &[mark]), shot)?;
            return self.spawned(line, Box::new(move || once.end()));
        }
        let env: Vec<(&str, &str)> = spec
            .env
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let place = (houses.runtime.as_str(), container.as_str(), run);
        let said = (spec.script.as_str(), spec.command.as_str());
        let (line, beyond) = inside(place, said, (&spec.folder, &env));
        self.spawned(line, Box::new(move || beyond.end()))
    }

    fn spawned(&self, mut line: Command, ending: Ending) -> Result<Child, String> {
        let child = line
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("cannot run the containers of this machine: {error}"))?;
        *self.ending.lock().unwrap_or_else(PoisonError::into_inner) = Some(ending);
        if self.stopped() {
            self.stop();
        }
        Ok(child)
    }

    fn told(&self, line: &Line, run: &str, pieces: &Receiver<Vec<u8>>) -> u64 {
        let mut from = 0;
        loop {
            match pieces.recv_timeout(LOOK) {
                Ok(first) => {
                    let all = gathered(pieces, first);
                    if !line.give((run, from), &all) {
                        self.stop();
                        return from;
                    }
                    from += all.len() as u64;
                }
                Err(RecvTimeoutError::Timeout) if self.stopped() => return from,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return from,
            }
        }
    }

    pub fn carry(
        &self,
        line: &Arc<Line>,
        (houses, run): (&Houses, &str),
        spec: Result<Spec, String>,
    ) {
        let began = spec.and_then(|spec| {
            let _busy = houses.busy(&spec.task);
            self.began((houses, run), &spec)
                .map(|child| (child, houses.busy(&spec.task)))
        });
        let status = match began {
            Ok((child, _busy)) => self.followed(line, run, child),
            Err(why) => {
                line.give((run, 0), format!("{why}\n").as_bytes());
                FAILED
            }
        };
        let status = Value::Number(f64::from(status));
        line.insist(
            "over",
            &object(vec![
                ("run", string(run)),
                ("status", status),
                ("lacks", string(&houses.stock.lacking())),
            ]),
        );
    }

    fn followed(&self, line: &Arc<Line>, run: &str, mut child: Child) -> i32 {
        if let Some(input) = child.stdin.take() {
            let (line, run) = (Arc::clone(line), run.to_string());
            thread::spawn(move || fed(&line, &run, input));
        }
        if let Some(mut output) = child.stdout.take() {
            let (sender, pieces) = sync_channel(PIECES);
            thread::spawn(move || heard(&mut output, &sender));
            self.told(line, run, &pieces);
        }
        if self.stopped() {
            let _ = child.kill();
        }
        let status = child.wait().ok().and_then(|status| status.code());
        status.unwrap_or(-1)
    }
}
