use crate::keys::Key;
use crate::keys::KeyParser;
use std::io;
use std::io::BufRead;
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

const LOOK_MS: i32 = 50;

pub(super) fn plain_answer<R: BufRead>(input: &mut R) -> Result<Option<String>, String> {
    loop {
        let mut line = String::new();
        let count = input
            .read_line(&mut line)
            .map_err(|e| format!("cannot read input: {e}"))?;
        if count == 0 {
            return Ok(None);
        }
        let answer = line.trim();
        if !answer.is_empty() {
            return Ok(Some(answer.to_string()));
        }
    }
}

pub(super) fn spawn_reader(paused: Arc<AtomicBool>) -> Receiver<Key> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || read_keys(io::stdin().lock(), sender, &paused));
    receiver
}

pub(super) fn settle() {
    thread::sleep(Duration::from_millis(3 * LOOK_MS as u64));
}

fn read_keys(mut input: impl Read, sender: Sender<Key>, paused: &AtomicBool) {
    let mut parser = KeyParser::new();
    let mut buffer = [0u8; 8192];
    loop {
        if paused.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(LOOK_MS as u64));
            continue;
        }
        if !crate::tty::typed_within(LOOK_MS) {
            continue;
        }
        let count = match input.read(&mut buffer) {
            Ok(0) => return,
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        };
        for key in parser.feed(&buffer[..count]) {
            if sender.send(key).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::plain_answer;

    #[test]
    fn plain_answers_skip_blank_lines_and_trim() {
        let mut input: &[u8] = b"\n  hi  \r\nrest";
        assert_eq!(
            plain_answer(&mut input).expect("first"),
            Some("hi".to_string())
        );
        assert_eq!(
            plain_answer(&mut input).expect("second"),
            Some("rest".to_string())
        );
        assert_eq!(plain_answer(&mut input).expect("end"), None);
    }
}
