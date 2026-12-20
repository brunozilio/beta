use std::io::Read;
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use json::Value;

use crate::files::{self, same};
use crate::line;
use crate::roles::{CLIENT_SIDE, DAEMON_SIDE, Role, is_nonce, nonce, proving, signed};
use crate::value::{kind, object, string, text};

const PROOF_WAIT: Duration = Duration::from_secs(3);
const LONGEST: usize = 4096;

pub fn unproven() -> String {
    format!(
        "the program on the remote daemon's port did not prove it holds this computer's remote secret: a daemon of an older build may still be running; end its process (`{name} daemon run`) and start {name} again",
        name = sys::brand::name()
    )
}

pub fn proved(socket: &TcpStream, home: &Path, role: Role) -> Result<String, String> {
    let secret = files::secret(home)?;
    let ours = nonce()?;
    let challenge = object(vec![
        ("type", string("challenge")),
        ("nonce", string(ours.as_str())),
    ]);
    line::send(socket, &challenge.to_json())
        .map_err(|e| format!("the daemon closed the connection: {e}"))?;
    let answer = answered(socket)?;
    let theirs = text(&answer, "nonce");
    let expected = signed(&proving(&secret), DAEMON_SIDE, &[&ours]);
    let holds = kind(&answer) == "proof" && same(text(&answer, "proof"), &expected);
    if !holds || !is_nonce(theirs) {
        return Err(unproven());
    }
    Ok(signed(&role.key(&secret), CLIENT_SIDE, &[theirs, &ours]))
}

fn answered(socket: &TcpStream) -> Result<Value, String> {
    socket
        .set_read_timeout(Some(PROOF_WAIT))
        .map_err(|e| format!("cannot wait for the daemon: {e}"))?;
    let mut read = Vec::new();
    let mut byte = [0u8; 1];
    let mut reading = socket;
    while read.len() < LONGEST {
        match reading.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => break,
            Ok(1) => read.push(byte[0]),
            _ => return Err(unproven()),
        }
    }
    socket
        .set_read_timeout(None)
        .map_err(|e| format!("cannot keep the remote link: {e}"))?;
    let text = String::from_utf8(read).map_err(|_| unproven())?;
    json::parse(text.trim()).map_err(|_| unproven())
}
