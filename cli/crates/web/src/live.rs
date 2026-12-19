use json::Value;
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use ws::{Message, Reading};

const LARGEST: usize = 1024 * 1024;
const BEAT: Duration = Duration::from_secs(25);
const FROM_A_BROWSER: Reading = Reading {
    masked: true,
    largest: LARGEST,
};

fn hello(pass: &str) -> String {
    let field = |name: &str, value: &str| (name.to_string(), Value::String(value.to_string()));
    Value::Object(vec![field("type", "phone"), field("key", pass)]).to_json()
}

fn shut(sockets: &[&TcpStream]) {
    for socket in sockets {
        let _ = socket.shutdown(Shutdown::Both);
    }
}

pub fn bridge(browser: TcpStream, port: u16, pass: &str) -> Result<(), String> {
    let gone = |error: std::io::Error| format!("the daemon is not reachable: {error}");
    let mut daemon = TcpStream::connect(("127.0.0.1", port)).map_err(gone)?;
    writeln!(daemon, "{}", hello(pass)).map_err(gone)?;
    let reading = daemon.try_clone().map_err(gone)?;
    let writer = Arc::new(Mutex::new(browser.try_clone().map_err(gone)?));
    let out = Arc::clone(&writer);
    let (down_browser, down_daemon) = (
        browser.try_clone().map_err(gone)?,
        daemon.try_clone().map_err(gone)?,
    );
    thread::spawn(move || {
        for line in BufReader::new(reading).lines().map_while(Result::ok) {
            let mut out = out.lock().unwrap_or_else(PoisonError::into_inner);
            if ws::write_text(&mut *out, &line).is_err() {
                break;
            }
        }
        shut(&[&down_browser, &down_daemon]);
    });
    beat(&writer);
    let mut browser = browser;
    while let Ok(message) = ws::read_message(&mut browser, FROM_A_BROWSER) {
        match message {
            Message::Text(text) => {
                let line = text.replace(['\n', '\r'], " ");
                if writeln!(daemon, "{line}").is_err() {
                    break;
                }
            }
            Message::Ping(payload) => {
                let mut out = writer.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = ws::write_pong(&mut *out, &payload);
            }
            Message::Close => break,
        }
    }
    shut(&[&browser, &daemon]);
    Ok(())
}

fn beat(writer: &Arc<Mutex<TcpStream>>) {
    let weak = Arc::downgrade(writer);
    thread::spawn(move || {
        loop {
            thread::sleep(BEAT);
            let Some(writer) = weak.upgrade() else {
                return;
            };
            let mut out = writer.lock().unwrap_or_else(PoisonError::into_inner);
            if ws::write_text(&mut *out, r#"{"type":"beat"}"#).is_err() {
                return;
            }
        }
    });
}
