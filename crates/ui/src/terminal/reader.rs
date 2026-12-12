use crate::keys::Key;
use crate::keys::KeyParser;
use std::io;
use std::io::BufRead;
use std::io::Read;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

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

const ESCAPE_WAIT: Duration = Duration::from_millis(50);

pub(super) fn spawn_reader() -> Receiver<Key> {
    let (bytes, chunks) = mpsc::channel();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || read_bytes(io::stdin().lock(), bytes));
    thread::spawn(move || read_keys(chunks, sender));
    receiver
}

fn read_bytes(mut input: impl Read, bytes: Sender<Vec<u8>>) {
    let mut buffer = [0u8; 8192];
    loop {
        let count = match input.read(&mut buffer) {
            Ok(0) => return,
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        };
        if bytes.send(buffer[..count].to_vec()).is_err() {
            return;
        }
    }
}

fn read_keys(chunks: Receiver<Vec<u8>>, sender: Sender<Key>) {
    let mut parser = KeyParser::new();
    loop {
        let next = if parser.waiting() {
            chunks.recv_timeout(ESCAPE_WAIT)
        } else {
            chunks.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        let keys = match next {
            Ok(chunk) => parser.feed(&chunk),
            Err(RecvTimeoutError::Timeout) => parser.flush(),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        for key in keys {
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
