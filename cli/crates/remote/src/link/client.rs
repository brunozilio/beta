use std::io::{self, BufRead, BufReader};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use json::Value;

use super::proved::{proved, unproven};
use crate::daemon::pages::{Page, carried};
use crate::files::read_ports;
use crate::line;
use crate::value::{kind, object, string, text};

const CONNECT_WAIT: Duration = Duration::from_millis(500);
pub(super) const REPLY_WAIT: Duration = Duration::from_secs(3);
const PAGE_WAIT: Duration = Duration::from_secs(45);
pub(super) const NOT_RUNNING: &str = "the daemon is not running";

fn unreached(problem: io::Error) -> String {
    match problem.kind() {
        io::ErrorKind::ConnectionRefused => NOT_RUNNING.to_string(),
        _ => format!("the daemon did not answer: {problem}"),
    }
}

fn dial(home: &Path) -> Result<(TcpStream, String), String> {
    let ports = read_ports(home).ok_or(NOT_RUNNING)?;
    let address = SocketAddr::from(([127, 0, 0, 1], ports.agent));
    let socket = TcpStream::connect_timeout(&address, CONNECT_WAIT).map_err(unreached)?;
    line::prompt(&socket);
    let proof = proved(&socket, home)?;
    Ok((socket, proof))
}

fn exchange(socket: &TcpStream, message: &Value, within: Duration) -> Result<Value, String> {
    line::send(socket, &message.to_json())
        .map_err(|e| format!("the daemon closed the connection: {e}"))?;
    socket
        .set_read_timeout(Some(within))
        .map_err(|e| format!("cannot wait for the daemon: {e}"))?;
    let mut line = String::new();
    BufReader::new(socket)
        .read_line(&mut line)
        .map_err(|e| format!("the daemon did not answer: {e}"))?;
    let reply = json::parse(line.trim()).map_err(|_| "the daemon did not answer")?;
    match kind(&reply) {
        "error" => Err(text(&reply, "text").to_string()),
        _ => Ok(reply),
    }
}

pub(super) fn asked(
    home: &Path,
    (kind, given): (&str, Vec<(&str, Value)>),
    within: Duration,
) -> Result<Value, String> {
    let (socket, proof) = dial(home)?;
    let mut fields = vec![("type", string(kind)), ("proof", string(proof))];
    fields.extend(given);
    exchange(&socket, &object(fields), within)
}

pub(super) fn control(home: &Path, kind: &str) -> Result<Value, String> {
    asked(home, (kind, Vec::new()), REPLY_WAIT)
}

pub fn running(home: &Path) -> bool {
    built(home).is_some()
}

pub fn built(home: &Path) -> Option<u64> {
    probe(home).ok().flatten()
}

pub fn probe(home: &Path) -> Result<Option<u64>, String> {
    match control(home, "ping") {
        Ok(pong) => Ok(Some(
            pong.get("built").and_then(Value::as_f64).unwrap_or(0.0) as u64,
        )),
        Err(problem) if problem == unproven() => Err(problem),
        Err(_) => Ok(None),
    }
}

pub fn stop(home: &Path) -> Result<(), String> {
    control(home, "stop").map(|_| ())
}

pub fn stop_all(home: &Path) -> Result<(), String> {
    let given = vec![("all", Value::Bool(true))];
    asked(home, ("stop", given), PAGE_WAIT).map(|_| ())
}

pub fn open_page(home: &Path, page: &Page) -> Result<String, String> {
    let given = vec![
        ("on", Value::Bool(true)),
        ("plugin", string(page.plugin)),
        ("workspace", string(page.workspace)),
        ("environment", carried(&page.environment)),
    ];
    let reply = asked(home, ("page", given), PAGE_WAIT)?;
    Ok(text(&reply, "address").to_string())
}

pub fn close_page(home: &Path, plugin: &str) -> Result<bool, String> {
    let given = vec![("on", Value::Bool(false)), ("plugin", string(plugin))];
    let reply = asked(home, ("page", given), PAGE_WAIT)?;
    Ok(reply.get("was") == Some(&Value::Bool(true)))
}

pub fn web(home: &Path, on: bool) -> Result<String, String> {
    let given = vec![("on", Value::Bool(on))];
    let reply = asked(home, ("web", given), REPLY_WAIT)?;
    Ok(text(&reply, "address").to_string())
}
