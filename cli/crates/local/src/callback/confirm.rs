use super::accept;
use super::page::{escape, respond, send};
use super::visit::{Visit, loopback, parse, read_body, read_head, value_of};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

const HTML: &str = "text/html; charset=utf-8";
const GUARD: &str = "content-security-policy: default-src 'none'; frame-ancestors 'none'\r\nx-frame-options: DENY\r\nreferrer-policy: no-referrer\r\n";
const ELSEWHERE: &str = "Answer in the tab that asked you to confirm the sign-in.";
const FOREIGN: &str = "Only the page that asked may answer; start the sign-in again.";
const LOCAL: &str = "Use the address the sign-in gave you.";

type Refused = (&'static str, &'static str);

pub(super) struct Question<'a> {
    pub(super) path: &'a str,
    pub(super) text: &'a str,
    pub(super) token: &'a str,
}

pub(super) fn ask(stream: &mut TcpStream, question: &Question) {
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Sign-in</title><p>{}</p><form method=\"post\" action=\"{}\"><input type=\"hidden\" name=\"token\" value=\"{}\"><button name=\"choice\" value=\"continue\">{}</button> <button name=\"choice\" value=\"cancel\">{}</button></form>",
        escape(&words::translate(question.text)),
        escape(question.path),
        escape(question.token),
        escape(&words::translate("Continue signing in")),
        escape(&words::translate("Cancel")),
    );
    send(stream, "200 OK", GUARD, HTML, &body);
    let _ = stream.shutdown(Shutdown::Both);
}

fn same(given: &str, wanted: &str) -> bool {
    let differing = given
        .bytes()
        .zip(wanted.bytes())
        .fold(0u8, |seen, (one, other)| seen | (one ^ other));
    !wanted.is_empty() && given.len() == wanted.len() && differing == 0
}

fn foreign(visit: &Visit) -> bool {
    let site = !visit.site.is_empty() && visit.site != "same-origin";
    let origin = !visit.origin.is_empty() && visit.origin != format!("http://{}", visit.host);
    site || origin
}

fn chosen(stream: &mut TcpStream, visit: &Visit, question: &Question) -> Result<bool, Refused> {
    if visit.method != "POST" || visit.path != question.path {
        return Err(("400 Bad Request", ELSEWHERE));
    }
    if !loopback(&visit.host) {
        return Err(("400 Bad Request", LOCAL));
    }
    if foreign(visit) {
        return Err(("403 Forbidden", FOREIGN));
    }
    let body = read_body(stream, visit.length).unwrap_or_default();
    let token = value_of(&body, "token").unwrap_or_default();
    if !same(&token, question.token) {
        return Err(("403 Forbidden", FOREIGN));
    }
    Ok(value_of(&body, "choice").as_deref() == Some("continue"))
}

pub(super) fn answered(
    socket: &TcpListener,
    deadline: Instant,
    stopped: &AtomicBool,
    question: &Question,
) -> Result<Option<(TcpStream, bool)>, String> {
    loop {
        let Some(mut stream) = accept(socket, deadline, stopped)? else {
            return Ok(None);
        };
        let Some(visit) = read_head(&mut stream).as_deref().and_then(parse) else {
            continue;
        };
        match chosen(&mut stream, &visit, question) {
            Ok(agreed) => return Ok(Some((stream, agreed))),
            Err((status, text)) => respond(&mut stream, status, "", &words::translate(text)),
        }
    }
}

#[cfg(test)]
mod tests;
