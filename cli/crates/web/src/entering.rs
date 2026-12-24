use crate::own::device;
use crate::site::{Site, entry, object, refuse, reply};
use httpd::{Request, Responder};
use json::Value;
use std::thread;
use std::time::Duration;

pub(crate) const SLOW: Duration = Duration::from_millis(400);
const LONGEST_BODY: usize = 4_096;

impl Site {
    pub(crate) fn seat(&self, entry: &str, request: &Request) -> String {
        let device = device(request.header("User-Agent").unwrap_or(""));
        self.door.held().entries.on(entry, &device);
        self.cookie(entry, self.door.left(entry))
    }

    pub(crate) fn stay(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if !self.ours(request) {
            return refuse(responder, 403, "ask from the server's own page");
        }
        match entry(request).filter(|entry| self.door.stay(entry)) {
            Some(entry) => {
                let cookie = self.seat(entry, request);
                let headers = [("Set-Cookie", cookie.as_str())];
                reply(responder, 200, &headers, &object(Vec::new()))
            }
            None => refuse(responder, 401, "enter first"),
        }
    }

    pub(crate) fn alone(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if !self.ours(request) {
            return refuse(responder, 403, "ask from the server's own page");
        }
        let Some((person, ended)) = entry(request).and_then(|entry| self.door.alone(entry)) else {
            return refuse(responder, 401, "enter first");
        };
        (self.noted)(Some(&person), "leave others");
        let told = object(vec![("ended", Value::Number(ended as f64))]);
        reply(responder, 200, &[], &told)
    }

    pub(crate) fn enter(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if !self.ours(request) || request.body.len() > LONGEST_BODY {
            return refuse(responder, 403, "enter from the server's own page");
        }
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let text = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or("");
        let entered = match (text("name").trim(), text("code").trim()) {
            ("", "") => self.door.enter(text("key").trim()),
            ("", code) => self.door.redeem(code),
            (name, _) => self.door.sign_in(name, text("password")),
        };
        let tried = || self.door.known(text("name").trim());
        match entered {
            Err(busy) => {
                (self.noted)(tried().as_ref(), "enter refused");
                refuse(responder, 429, &busy)
            }
            Ok(Some(entry)) => {
                (self.noted)(self.door.inside(&entry).as_ref(), "enter");
                let cookie = self.seat(&entry, request);
                let headers = [("Set-Cookie", cookie.as_str())];
                reply(responder, 200, &headers, &object(Vec::new()))
            }
            Ok(None) => {
                thread::sleep(SLOW);
                (self.noted)(tried().as_ref(), "enter refused");
                refuse(
                    responder,
                    401,
                    "that name and password do not open this server",
                )
            }
        }
    }

    pub(crate) fn leave(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if !self.ours(request) {
            return refuse(responder, 403, "leave from the server's own page");
        }
        if let Some(person) = self.inside(request) {
            (self.noted)(Some(&person), "leave");
        }
        if let Some(entry) = entry(request) {
            self.door.leave(entry);
        }
        let cookie = self.cookie("", 0);
        let headers = [("Set-Cookie", cookie.as_str())];
        reply(responder, 200, &headers, &object(Vec::new()))
    }
}
