use crate::site::{Site, object, refuse, reply};
use access::Principal;
use httpd::{Request, Responder};
use json::Value;

const LONGEST: usize = 256;

impl Site {
    pub(crate) fn saved(&self, person: &Principal) -> Option<&'static str> {
        words::known(&self.people.as_ref()?.language(&person.id))
    }

    pub(crate) fn speak(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if !self.ours(request) || request.body.len() > LONGEST {
            return refuse(responder, 403, "ask from the server's own page");
        }
        let (Some(person), Some(people)) = (self.entered(request), &self.people) else {
            return refuse(responder, 401, "enter first");
        };
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let asked = body.get("language").and_then(Value::as_str).unwrap_or("");
        let Some(language) = words::known(asked).filter(|known| *known == asked) else {
            return refuse(responder, 400, "choose one of the languages listed");
        };
        if let Err(why) = people.speak(&person.id, language) {
            return refuse(responder, 500, &why);
        }
        let told = object(vec![("language", Value::String(language.to_string()))]);
        reply(responder, 200, &[], &told)
    }
}
