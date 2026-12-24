use crate::entering::SLOW;
use crate::entries::Device;
use crate::site::{Site, entry, object, refuse, reply};
use httpd::{Request, Responder};
use json::Value;
use std::thread;

const LONGEST_BODY: usize = 4_096;
const APART: &str = "ask from the server's own page";
const OUTSIDE: &str = "enter first";
const WRONG: &str = "that is not your password";
const UNKNOWN: &str = "Unknown device";
const BROWSERS: [(&str, &str); 6] = [
    ("Edg", "Edge"),
    ("OPR/", "Opera"),
    ("Firefox/", "Firefox"),
    ("FxiOS/", "Firefox"),
    ("Chrome/", "Chrome"),
    ("CriOS/", "Chrome"),
];
const SYSTEMS: [(&str, &str); 7] = [
    ("iPhone", "iPhone"),
    ("iPad", "iPad"),
    ("Android", "Android"),
    ("Mac OS X", "macOS"),
    ("Windows", "Windows"),
    ("CrOS", "ChromeOS"),
    ("Linux", "Linux"),
];

pub(crate) fn device(agent: &str) -> String {
    let named = |known: &[(&str, &'static str)]| {
        let found = known.iter().find(|(mark, _)| agent.contains(mark));
        found.map(|(_, name)| *name)
    };
    let safari = agent.contains("Safari/").then_some("Safari");
    let parts = [named(&BROWSERS).or(safari), named(&SYSTEMS)];
    let parts: Vec<&str> = parts.into_iter().flatten().collect();
    match parts.is_empty() {
        true => UNKNOWN.to_string(),
        false => parts.join(", "),
    }
}

impl Site {
    fn body(&self, request: &Request) -> Option<Value> {
        let fits = self.ours(request) && request.body.len() <= LONGEST_BODY;
        let body = || json::parse(&String::from_utf8_lossy(&request.body));
        fits.then(|| body().unwrap_or(Value::Null))
    }

    pub(crate) fn devices(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let here = entry(request).unwrap_or("");
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, OUTSIDE);
        };
        let found = self.door.held().entries.devices(here, &person.id);
        let each = |device: Device| {
            object(vec![
                ("id", Value::String(device.id)),
                ("name", Value::String(device.name)),
                ("used", Value::Number(device.used as f64 * 1000.0)),
                ("here", Value::Bool(device.here)),
            ])
        };
        let devices = Value::Array(found.into_iter().map(each).collect());
        reply(responder, 200, &[], &object(vec![("devices", devices)]))
    }

    pub(crate) fn ends(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let Some(body) = self.body(request) else {
            return refuse(responder, 403, APART);
        };
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, OUTSIDE);
        };
        let wanted = body.get("id").and_then(Value::as_str).unwrap_or("");
        if !self.door.held().entries.end(&person.id, wanted) {
            return refuse(responder, 404, "that device is no longer signed in");
        }
        (self.noted)(Some(&person), "leave device");
        self.devices(request, responder)
    }

    pub(crate) fn repassword(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let Some(body) = self.body(request) else {
            return refuse(responder, 403, APART);
        };
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, OUTSIDE);
        };
        if self
            .door
            .known(&person.name)
            .is_none_or(|own| own.id != person.id)
        {
            return refuse(responder, 403, "this account has no password here");
        }
        let text = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or("");
        match self.door.proves(&person.name, text("current")) {
            Err(busy) => return refuse(responder, 429, &busy),
            Ok(false) => {
                thread::sleep(SLOW);
                (self.noted)(Some(&person), "password refused");
                return refuse(responder, 403, WRONG);
            }
            Ok(true) => {}
        }
        if let Err(why) = self.door.renews(&person.name, text("password")) {
            return refuse(responder, 400, &why);
        }
        (self.noted)(Some(&person), "password change");
        let entered = self.door.sign_in(&person.name, text("password"));
        let Some(fresh) = entered.ok().flatten() else {
            return refuse(responder, 401, OUTSIDE);
        };
        let mut held = self.door.held();
        for other in held.entries.devices(&fresh, &person.id) {
            if !other.here {
                held.entries.end(&person.id, &other.id);
            }
        }
        drop(held);
        let cookie = self.seat(&fresh, request);
        reply(
            responder,
            200,
            &[("Set-Cookie", &cookie)],
            &object(Vec::new()),
        )
    }
}

#[cfg(test)]
mod tests;
