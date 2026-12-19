use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use encoding::base64;

use super::RPC;
use super::proof::{self, NONCE};
use crate::value::{object, string, text};

const REMOTE_WAIT: Duration = Duration::from_secs(200);
pub const NONCE_HEADER: &str = "x-hub-nonce";
pub const PROOF_HEADER: &str = "x-hub-proof";

struct Answer {
    head: String,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        let lines = self.head.split("\r\n").skip(1);
        let mut pairs = lines.filter_map(|line| line.split_once(':'));
        let found = pairs.find(|(key, _)| key.trim().eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.trim())
    }
}

fn post(port: u16, body: &str, headers: &[(&str, &str)]) -> Result<Answer, String> {
    let failed = |error: std::io::Error| error.to_string();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).map_err(failed)?;
    stream.set_read_timeout(Some(REMOTE_WAIT)).map_err(failed)?;
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let head = format!(
        "POST {RPC} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).map_err(failed)?;
    stream.write_all(body.as_bytes()).map_err(failed)?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).map_err(failed)?;
    let end = answer.windows(4).position(|window| window == b"\r\n\r\n");
    let start = end.ok_or("the answer has no body")? + 4;
    let body = answer.split_off(start);
    Ok(Answer {
        head: String::from_utf8_lossy(&answer).into_owned(),
        body,
    })
}

fn stranger(port: u16) -> String {
    format!(
        "the program listening on 127.0.0.1:{port} did not prove it holds this install's browser key, so nothing was sent to it. Close every {} session and whatever else holds that port, then start {} again.",
        toolbox::brand::title(),
        sys::brand::name()
    )
}

fn greeted(port: u16, link: &[u8; 32]) -> Result<[u8; NONCE], String> {
    let mine = proof::nonce()?;
    let greeting = object(vec![
        ("op", string("greet")),
        ("nonce", string(base64::encode(&mine))),
    ]);
    let answer = post(port, &greeting.to_json(), &[])?;
    let answer = json::parse(&String::from_utf8_lossy(&answer.body)).map_err(|_| stranger(port))?;
    let theirs = proof::nonce_of(text(&answer, "nonce")).ok_or_else(|| stranger(port))?;
    let expected = proof::signed(link, "hub", &[&mine, &theirs]);
    if !proof::same(text(&answer, "proof").as_bytes(), expected.as_bytes()) {
        return Err(stranger(port));
    }
    Ok(theirs)
}

pub fn asked(port: u16, key: &[u8], body: &str) -> Result<Vec<u8>, String> {
    let link = proof::link_key(key);
    let theirs = greeted(port, &link)?;
    let nonce = base64::encode(&theirs);
    let shown = proof::signed(&link, "client", &[&theirs, body.as_bytes()]);
    let headers = [
        (NONCE_HEADER, nonce.as_str()),
        (PROOF_HEADER, shown.as_str()),
    ];
    let answer = post(port, body, &headers)?;
    let expected = proof::signed(&link, "answer", &[&theirs, &answer.body]);
    let shown = answer.header(PROOF_HEADER).unwrap_or_default();
    if !proof::same(shown.as_bytes(), expected.as_bytes()) {
        return Err(stranger(port));
    }
    Ok(answer.body)
}

#[cfg(test)]
mod tests;
