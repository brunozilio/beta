use std::net::TcpStream;

use json::Value;

use super::{Control, Hurried, Lines, reply};
use crate::roles::{DAEMON_SIDE, is_nonce, nonce, signed};
use crate::value::{kind, object, string, text};

pub const CHALLENGE: &str = "challenge";

pub struct Proved {
    pub hello: Value,
    pub nonces: Option<[String; 2]>,
}

impl Proved {
    pub fn admitted(&self, control: &Control) -> bool {
        let given = kind(&self.hello);
        self.nonces.as_ref().is_some_and(|[ours, theirs]| {
            let proof = text(&self.hello, "proof");
            control.keys.proves(given, proof, &[ours, theirs])
        })
    }
}

pub fn greeted(
    control: &Control,
    socket: &TcpStream,
    first: Value,
    lines: &mut Lines<Hurried>,
) -> Option<Proved> {
    if kind(&first) != CHALLENGE {
        return Some(Proved {
            hello: first,
            nonces: None,
        });
    }
    let theirs = text(&first, "nonce");
    if !is_nonce(theirs) {
        return None;
    }
    let ours = nonce().ok()?;
    let proof = signed(&control.keys.proving, DAEMON_SIDE, &[theirs]);
    let answer = object(vec![
        ("type", string("proof")),
        ("proof", string(proof)),
        ("nonce", string(ours.as_str())),
    ]);
    if !reply(socket, &answer) {
        return None;
    }
    let hello = json::parse(&lines.next()?).unwrap_or(Value::Null);
    Some(Proved {
        hello,
        nonces: Some([ours, theirs.to_string()]),
    })
}
