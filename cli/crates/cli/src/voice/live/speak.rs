use super::reading::Reading;
use super::{Shared, Spoken};
use speech::{Manner, Voice};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_millis(150);
const IDLE: Duration = Duration::from_millis(900);
const AT_ONCE: usize = 300;

fn said(shared: &Shared, voice: &Voice, text: &str) {
    for part in speech::parts(text, AT_ONCE.min(voice.longest())) {
        if shared.silenced.load(Ordering::SeqCst) || shared.stop.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(samples) = voice.say(&part, Manner::default()) {
            let _ = shared.duplex.play(&samples);
        }
    }
}

fn heeded(shared: &Shared, reading: &mut Reading, message: Spoken) -> bool {
    match message {
        Spoken::Begin => {
            *reading = Reading::default();
            shared.silenced.store(false, Ordering::SeqCst);
            shared.duplex.hush();
            false
        }
        Spoken::Text(piece) => {
            reading.add(&piece);
            false
        }
        Spoken::Pause => true,
    }
}

pub fn speak(
    shared: Arc<Shared>,
    (folder, name): (std::path::PathBuf, String),
    said_to: Receiver<Spoken>,
    ready: Sender<Result<(), String>>,
) {
    let voice = match Voice::open(&folder, &name) {
        Ok(voice) => voice,
        Err(problem) => {
            let _ = ready.send(Err(problem));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut reading = Reading::default();
    let mut last = Instant::now();
    while !shared.stop.load(Ordering::SeqCst) {
        let all = match said_to.recv_timeout(WAIT) {
            Ok(message) => {
                last = Instant::now();
                heeded(&shared, &mut reading, message)
            }
            Err(RecvTimeoutError::Timeout) => reading.waiting() && last.elapsed() >= IDLE,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Some(text) = reading.ready(all) {
            said(&shared, &voice, &text);
        }
    }
}
