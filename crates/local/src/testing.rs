use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

static COUNT: AtomicUsize = AtomicUsize::new(0);

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let id = COUNT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("local-{}-{id}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).expect("the test folder can be created");
        Folder(path)
    }

    pub fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    pub fn join(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port exists");
    listener.local_addr().expect("the port is known").port()
}

pub struct Step {
    bytes: Vec<u8>,
    wait_ms: u64,
}

impl Step {
    pub fn send(text: &str, wait_ms: u64) -> Self {
        Step {
            bytes: text.as_bytes().to_vec(),
            wait_ms,
        }
    }
}

pub struct Server {
    port: u16,
    seen: Arc<Mutex<Vec<String>>>,
}

fn request_of(stream: &mut impl Read) -> String {
    let mut data = Vec::new();
    let mut byte = [0u8; 1];
    while !data.ends_with(b"\r\n\r\n") && stream.read_exact(&mut byte).is_ok() {
        data.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&data).into_owned();
    let length = head
        .to_lowercase()
        .lines()
        .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; length];
    let _ = stream.read_exact(&mut body);
    head + &String::from_utf8_lossy(&body)
}

fn play(stream: &mut TcpStream, script: Vec<Step>) {
    for step in script {
        thread::sleep(Duration::from_millis(step.wait_ms));
        if stream.write_all(&step.bytes).is_err() || stream.flush().is_err() {
            return;
        }
    }
}

impl Server {
    pub fn start(scripts: Vec<Vec<Step>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port exists");
        let port = listener.local_addr().expect("the port is known").port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        thread::spawn(move || {
            for script in scripts {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let request = request_of(&mut stream);
                record
                    .lock()
                    .expect("the log is not poisoned")
                    .push(request);
                play(&mut stream, script);
            }
        });
        Server { port, seen }
    }

    pub fn file(bytes: &[u8]) -> Vec<Step> {
        let head = format!("HTTP/1.1 200 X\r\ncontent-length: {}\r\n\r\n", bytes.len());
        vec![
            Step::send(&head, 0),
            Step {
                bytes: bytes.to_vec(),
                wait_ms: 0,
            },
        ]
    }

    pub fn reply(status: u16, body: &str) -> Vec<Step> {
        vec![Step::send(
            &format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            ),
            0,
        )]
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    pub fn requests(&self) -> Vec<String> {
        self.seen.lock().expect("the log is not poisoned").clone()
    }
}
