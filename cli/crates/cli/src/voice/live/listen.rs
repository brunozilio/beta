use super::Shared;
use speech::{Ear, Heard, Shrink, Turns};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};
use words::tr;

const EVERY: Duration = Duration::from_millis(20);
const FIRST: Duration = Duration::from_millis(1500);

pub type Ears = Box<dyn Fn(String) + Send>;

fn silent(shared: &Shared) -> bool {
    let started = Instant::now();
    while started.elapsed() < FIRST {
        thread::sleep(EVERY);
        if shared.duplex.heard().iter().any(|sample| *sample != 0.0) {
            return false;
        }
    }
    true
}

pub fn opened(shared: &Shared, folder: &std::path::Path) -> Result<Ear, String> {
    let ear = Ear::open(folder)?;
    match silent(shared) {
        true => Err(tr!(
            "the microphone gives only silence; allow this terminal in System Settings, Privacy & Security, Microphone, and try /voice again"
        )
        .to_string()),
        false => Ok(ear),
    }
}

pub fn listen(
    shared: Arc<Shared>,
    folder: std::path::PathBuf,
    ears: Ears,
    ready: Sender<Result<(), String>>,
) {
    let ear = match opened(&shared, &folder) {
        Ok(ear) => ear,
        Err(problem) => {
            let _ = ready.send(Err(problem));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut shrink = Shrink::default();
    let mut turns = Turns::default();
    while !shared.stop.load(Ordering::SeqCst) {
        thread::sleep(EVERY);
        let heard = shrink.push(&shared.duplex.heard());
        turns.strict(shared.duplex.playing());
        for event in turns.feed(&heard) {
            match event {
                Heard::Started if shared.duplex.playing() => {
                    shared.silenced.store(true, Ordering::SeqCst);
                    shared.duplex.hush();
                }
                Heard::Ended(sound) => {
                    if let Ok(text) = ear.hear(&sound)
                        && !text.is_empty()
                    {
                        ears(text);
                    }
                }
                Heard::Started | Heard::Dropped => {}
            }
        }
    }
}
