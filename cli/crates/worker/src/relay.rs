use crate::frames::{CLOSED, ENDED, INPUT, LOST, OUTPUT, REFUSED, read, send};
use crate::hub::{Closed, End, Handle, Hub, Said};
use crate::spec::Spec;
use crate::value::{number, object, string, text};
use encoding::sha256::sha256_hex;
use json::Value;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const FOLDER: &str = "remote";
const KEPT: &str = "workers.json";
const HELLO: Duration = Duration::from_secs(5);
const WAIT: Duration = Duration::from_secs(5);
const RANDOM: usize = 32;

fn file(home: &Path) -> PathBuf {
    home.join(FOLDER).join(KEPT)
}

pub(crate) fn random() -> Result<String, String> {
    let mut bytes = [0u8; RANDOM];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|error| format!("cannot read random bytes: {error}"))?;
    Ok(sha256_hex(&bytes))
}

pub(crate) fn keep(at: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = at.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    let draft = at.with_extension(format!("{}.new", std::process::id()));
    let _ = fs::remove_file(&draft);
    let mut options = OpenOptions::new();
    let mut opened = options
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&draft)?;
    opened.write_all(text.as_bytes())?;
    fs::rename(&draft, at)
}

fn fed(handle: &Handle, mut socket: TcpStream) -> bool {
    loop {
        match read(&mut socket) {
            Ok((INPUT, bytes)) => {
                if !handle.write(&bytes) {
                    return true;
                }
            }
            Ok((CLOSED, _)) => handle.close(),
            _ => return false,
        }
    }
}

fn told(handle: &Handle, socket: &mut TcpStream) -> io::Result<()> {
    loop {
        match handle.next(WAIT) {
            None => send(socket, OUTPUT, &[])?,
            Some(Said::Output(bytes)) => send(socket, OUTPUT, &bytes)?,
            Some(Said::End(End::Status(status))) => {
                return send(socket, ENDED, &status.to_be_bytes());
            }
            Some(Said::End(End::Lost)) => return send(socket, LOST, &[]),
        }
    }
}

fn serve(hub: &Hub, secret: &str, mut socket: TcpStream) -> io::Result<()> {
    socket.set_nodelay(true)?;
    socket.set_read_timeout(Some(HELLO))?;
    let (_, hello) = read(&mut socket)?;
    let hello = json::parse(&String::from_utf8_lossy(&hello)).unwrap_or(Value::Null);
    if sha256_hex(text(&hello, "secret").as_bytes()) != sha256_hex(secret.as_bytes()) {
        return Ok(());
    }
    socket.set_read_timeout(None)?;
    let spec = hello.get("spec").map(Spec::read);
    let spec = spec.and_then(Result::ok);
    let opened = spec.map(|spec| hub.open(&text(&hello, "worker"), &spec));
    let handle = match opened.unwrap_or(Err(Closed::Gone)) {
        Ok(handle) => handle,
        Err(Closed::Gone) => return send(&mut socket, LOST, &[]),
        Err(Closed::Old(why)) => return send(&mut socket, REFUSED, why.as_bytes()),
    };
    let handle = Arc::new(handle);
    let (feeding, reading) = (Arc::clone(&handle), socket.try_clone()?);
    let feeder = thread::spawn(move || {
        if !fed(&feeding, reading) {
            feeding.stop();
        }
    });
    let sent = told(&handle, &mut socket);
    let _ = socket.shutdown(Shutdown::Both);
    let _ = feeder.join();
    sent
}

pub fn listen(hub: &Hub, home: &Path) -> Result<(), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|error| format!("cannot listen for the workers' commands: {error}"))?;
    let port = listener.local_addr().map_or(0, |address| address.port());
    let secret = random()?;
    let kept = object(vec![
        ("port", Value::Number(f64::from(port))),
        ("secret", string(&secret)),
    ]);
    keep(&file(home), &kept.to_json())
        .map_err(|error| format!("cannot keep where the workers are reached: {error}"))?;
    let hub = hub.clone();
    thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let (hub, secret) = (hub.clone(), secret.clone());
            thread::spawn(move || serve(&hub, &secret, socket));
        }
    });
    Ok(())
}

pub(crate) fn dial(home: &Path, worker: &str, spec: &Spec) -> Result<TcpStream, String> {
    let lost = |error: io::Error| format!("cannot reach the server's workers: {error}");
    let kept = fs::read_to_string(file(home)).map_err(lost)?;
    let kept = json::parse(&kept)?;
    let port = u16::try_from(number(&kept, "port")).unwrap_or(0);
    let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(lost)?;
    socket.set_nodelay(true).map_err(lost)?;
    let hello = object(vec![
        ("secret", string(&text(&kept, "secret"))),
        ("worker", string(worker)),
        ("spec", spec.value()),
    ]);
    send(&mut socket, INPUT, hello.to_json().as_bytes()).map_err(lost)?;
    Ok(socket)
}

#[cfg(test)]
mod tests;
