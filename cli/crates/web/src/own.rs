use crate::entering::SLOW;
use crate::site::{Site, object, refuse, reply};
use httpd::{Request, Responder};
use json::Value;
use std::thread;

const LONGEST_BODY: usize = 4_096;
const APART: &str = "ask from the server's own page";
const OUTSIDE: &str = "enter first";
const WRONG: &str = "that is not your password";

impl Site {
    fn body(&self, request: &Request) -> Option<Value> {
        let fits = self.ours(request) && request.body.len() <= LONGEST_BODY;
        let body = || json::parse(&String::from_utf8_lossy(&request.body));
        fits.then(|| body().unwrap_or(Value::Null))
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
        self.door.held().entries.alone(&fresh, &person.id);
        let cookie = self.seat(&fresh);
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
