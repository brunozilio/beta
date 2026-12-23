use super::{Cloud, ENDED};
use json::Value;
use local::http::Http;
use remote::{Route, Viewer};
use sdk::ports::Http as _;
use std::io::{self, BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const SILENT: Duration = Duration::from_secs(16);
const LOOK: Duration = Duration::from_millis(100);
const TRIES: u32 = 5;
const AGAIN: Duration = Duration::from_millis(300);
const SECONDS: u64 = 15;
const MOST_POSTED: usize = 256 * 1024;

pub struct Linked {
    pub viewer: Viewer,
    pub root: String,
    pub link: String,
}

struct Posts {
    lines: Mutex<Option<Sender<String>>>,
    over: Arc<AtomicBool>,
}

impl Route for Posts {
    fn send(&self, text: &str) -> io::Result<()> {
        let gone = || io::Error::from(io::ErrorKind::BrokenPipe);
        if self.over.load(Ordering::SeqCst) {
            return Err(gone());
        }
        let lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let lines = lines.as_ref().ok_or_else(gone)?;
        lines.send(format!("{text}\n")).map_err(|_| gone())
    }

    fn close(&self) {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        drop(lines.take());
    }
}

struct Told {
    pieces: Receiver<Vec<u8>>,
    piece: Vec<u8>,
    at: usize,
    over: Arc<AtomicBool>,
}

impl Read for Told {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let start = Instant::now();
        while self.at == self.piece.len() {
            match self.pieces.recv_timeout(LOOK) {
                Ok(piece) => (self.piece, self.at) = (piece, 0),
                Err(RecvTimeoutError::Timeout)
                    if start.elapsed() < SILENT && !self.over.load(Ordering::SeqCst) => {}
                Err(_) => {
                    self.over.store(true, Ordering::SeqCst);
                    return Ok(0);
                }
            }
        }
        let count = buffer.len().min(self.piece.len() - self.at);
        buffer[..count].copy_from_slice(&self.piece[self.at..self.at + count]);
        self.at += count;
        Ok(count)
    }
}

fn refused(problem: &str) -> Vec<u8> {
    let text = |text: &str| Value::String(text.to_string());
    let told = Value::Object(vec![
        ("type".to_string(), text("error")),
        ("text".to_string(), text(problem)),
    ]);
    format!("{}\n", told.to_json()).into_bytes()
}

fn answered(status: u16, body: &[u8]) -> Vec<u8> {
    if status == 401 {
        return refused(ENDED);
    }
    let body = json::parse(&String::from_utf8_lossy(body)).unwrap_or(Value::Null);
    let said = body.get("error").and_then(Value::as_str);
    let said = said.map_or_else(
        || format!("the server answered with HTTP {status}; try again in a moment"),
        str::to_string,
    );
    refused(&said)
}

fn listening(cloud: &Cloud, after: &str, pieces: &Sender<Vec<u8>>, over: &AtomicBool) {
    let url = format!("{}/api/terminal?after={after}", cloud.address);
    let mut kept = Vec::new();
    let heard = Http.stream(&url, &cloud.headers(), "{}", &mut |head, bytes| {
        kept.extend_from_slice(bytes);
        if head.status != 200 {
            return true;
        }
        while let Some(end) = kept.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = kept.drain(..=end).collect();
            if let Some(told) = line.strip_prefix(b"data: ")
                && pieces.send(told.to_vec()).is_err()
            {
                return false;
            }
        }
        !over.load(Ordering::SeqCst)
    });
    let problem = match heard {
        Ok(head) if head.status == 200 => return,
        Ok(head) => answered(head.status, &kept),
        Err(problem) => refused(&problem),
    };
    let _ = pieces.send(problem);
}

fn batched(mut body: String, lines: &Receiver<String>) -> String {
    while body.len() < MOST_POSTED {
        let Ok(line) = lines.try_recv() else {
            break;
        };
        body.push_str(&line);
    }
    body
}

fn posting(cloud: &Cloud, link: &str, lines: &Receiver<String>, over: &AtomicBool) {
    let headers = cloud.headers();
    let mut turn = 0;
    while let Ok(first) = lines.recv() {
        turn += 1;
        let body = batched(first, lines);
        let url = format!(
            "{}/api/terminal/keys?link={link}&turn={turn}",
            cloud.address
        );
        let sent = (0..TRIES).any(|tried| {
            thread::sleep(AGAIN * tried);
            let reply = Http.post_within(&url, &headers, &body, SECONDS);
            let settled = |status: u16| status < 500;
            match reply {
                Ok(reply) if reply.status == 200 => true,
                Ok(reply) if settled(reply.status) => {
                    over.store(true, Ordering::SeqCst);
                    true
                }
                _ => false,
            }
        });
        if !sent || over.load(Ordering::SeqCst) {
            break;
        }
    }
    over.store(true, Ordering::SeqCst);
}

pub fn connect(cloud: &Cloud, after: &str) -> Result<Linked, String> {
    let over = Arc::new(AtomicBool::new(false));
    let (pieces, told) = channel();
    let (listener, stops) = (cloud.clone(), Arc::clone(&over));
    let after = after.to_string();
    thread::spawn(move || listening(&listener, &after, &pieces, &stops));
    let mut reader = BufReader::new(Told {
        pieces: told,
        piece: Vec::new(),
        at: 0,
        over: Arc::clone(&over),
    });
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("cannot read what the server says: {e}"))?;
    let first = json::parse(line.trim()).unwrap_or(Value::Null);
    let text = |name: &str| first.get(name).and_then(Value::as_str).unwrap_or("");
    if text("type") != "linked" {
        over.store(true, Ordering::SeqCst);
        return Err(match text("text") {
            "" => "the server did not answer; check the address and your network".to_string(),
            problem => problem.to_string(),
        });
    }
    let (link, root) = (text("link").to_string(), text("root").to_string());
    let (lines, typed) = channel();
    let (poster, stops, posted) = (cloud.clone(), Arc::clone(&over), link.clone());
    thread::spawn(move || posting(&poster, &posted, &typed, &stops));
    let posts = Posts {
        lines: Mutex::new(Some(lines)),
        over,
    };
    Ok(Linked {
        viewer: Viewer::over(Box::new(posts), reader),
        root,
        link,
    })
}

#[cfg(test)]
mod tests;
