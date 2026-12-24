use crate::board::STUCK;
use crate::mcp::bearer;
use crate::oauth::field;
use crate::site::{CREW, Site, answer_with, refuse};
use access::{Permission, Principal};
use httpd::{Request, Responder};
use json::Value;
use std::thread;

const PIECE: &str = "out";
const NOT_ALLOWED: &str = "only an administrator connects a worker; sign in as one, or use an API key of an administrator";

pub trait Crew: Send + Sync {
    fn answer(
        &self,
        what: &str,
        from: (&Principal, &str),
        asked: &Value,
        bytes: &[u8],
    ) -> (u16, Value);
}

fn said(request: &Request, what: &str) -> Value {
    if what != PIECE {
        let body = String::from_utf8_lossy(&request.body);
        return json::parse(&body).unwrap_or(Value::Null);
    }
    let from = field(&request.query, "from").parse::<f64>().unwrap_or(0.0);
    Value::Object(vec![
        (
            "run".to_string(),
            Value::String(field(&request.query, "run")),
        ),
        ("from".to_string(), Value::Number(from)),
    ])
}

impl Site {
    pub(crate) fn worker(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let linked = bearer(request).and_then(|token| self.door.linked(token));
        let Some((person, link)) = linked else {
            return refuse(responder, 401, "connect this worker again");
        };
        if !link.works() || !person.may(Permission::Manage) {
            return refuse(responder, 403, NOT_ALLOWED);
        }
        let Some(crew) = self.crew.clone() else {
            return refuse(responder, 503, "the board is not open; try again soon");
        };
        let what = request.path.strip_prefix(CREW).unwrap_or("").to_string();
        let asked = said(request, &what);
        let bytes = match what == PIECE {
            true => request.body.clone(),
            false => Vec::new(),
        };
        let socket = responder.take()?;
        let _ = socket.set_write_timeout(Some(STUCK));
        thread::spawn(move || {
            let (status, told) = crew.answer(&what, (&person, &link.id), &asked, &bytes);
            answer_with(socket, status, &told);
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
