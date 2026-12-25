use crate::board::Board;
use crate::people::Person;
use crate::portrait::{self, LARGEST};
use crate::routes::{Call, Refused, Told, refuse};
use crate::showing::Showing;
use crate::value::{object, string, text};
use crate::web::asked;
use access::{People, Profile};
use encoding::base64::{decode, encode};
use json::Value;

const LONGEST: usize = 64;

pub(crate) fn of<'a>(profiles: &'a [Profile], id: &str) -> Option<&'a Profile> {
    profiles.iter().find(|each| each.id == id)
}

pub(crate) fn shown<'a>(profiles: &'a [Profile], id: &str, given: &'a str) -> &'a str {
    let display = of(profiles, id).map_or("", |profile| profile.name.as_str());
    if display.is_empty() { given } else { display }
}

pub(crate) fn photo_of(profiles: &[Profile], id: &str) -> Value {
    string(of(profiles, id).map_or("", |profile| profile.photo.as_str()))
}

fn mine(people: &dyn People, person: &Person) -> Value {
    let profiles = people.profiles();
    let kept = people.all();
    let password = kept.iter().any(|each| each.name == person.id);
    let display = of(&profiles, &person.id).map_or("", |profile| profile.name.as_str());
    object(vec![
        ("id", string(&person.id)),
        ("name", string(shown(&profiles, &person.id, &person.name))),
        ("given", string(&person.name)),
        ("display", string(display)),
        ("photo", photo_of(&profiles, &person.id)),
        (
            "email",
            string(of(&profiles, &person.id).map_or("", |profile| profile.email.as_str())),
        ),
        ("password", Value::Bool(password)),
    ])
}

fn named(body: &Value) -> Result<&str, Refused> {
    let name = text(body, "name").trim();
    let plain = !name.chars().any(char::is_control);
    match plain && name.chars().count() <= LONGEST {
        true => Ok(name),
        false => Err(refuse(
            400,
            "write a display name of up to 64 characters on one line, or leave it empty",
        )),
    }
}

fn mailed(body: &Value) -> Result<String, Refused> {
    let wrong = "write an email such as ana@example.com, or leave it empty";
    access::email(text(body, "email")).map_err(|_| refuse(400, wrong))
}

fn pictured(body: &Value) -> Result<(Vec<u8>, &'static str), Refused> {
    let given = text(body, "photo");
    let bad = || refuse(400, "send the photo as base64");
    if given.len() > LARGEST.div_ceil(3) * 4 + 4 {
        return Err(refuse(400, "that photo is over 1 MB; send a smaller one"));
    }
    let bytes = decode(given).map_err(|_| bad())?;
    let kind = portrait::checked(&bytes).map_err(|why| Refused(400, why))?;
    Ok((bytes, kind))
}

fn conflict(why: String) -> Refused {
    Refused(409, why)
}

impl Board {
    pub(crate) fn spoken(&self, call: &Call) -> Value {
        let saved = Showing::known(&self.people.language(&call.person.id));
        let mut told = saved.unwrap_or_else(|| Showing::asked(call.query)).words();
        if let Value::Object(fields) = &mut told {
            fields.push(("saved".to_string(), Value::Bool(saved.is_some())));
        }
        told
    }

    fn photo_call(&self, call: &Call) -> Told {
        let id = asked(call.query, "id").unwrap_or_default();
        if call.person.alone && id != call.person.id {
            return Err(refuse(404, "no photo for that person"));
        }
        let profiles = self.people.profiles();
        let kept = of(&profiles, &id).map_or("", |profile| profile.photo.as_str());
        let bytes = self.people.photo(&id).filter(|_| !kept.is_empty());
        let data = bytes.map_or(String::new(), |bytes| {
            format!("data:{};base64,{}", portrait::media(kept), encode(&bytes))
        });
        Ok(object(vec![
            ("id", string(&id)),
            ("photo", string(kept)),
            ("data", string(data)),
        ]))
    }

    pub(crate) fn profile_call(&self, call: &Call) -> Told {
        let (people, id) = (self.people.as_ref(), call.person.id.as_str());
        match call.route {
            "GET /api/profile/photo" => return self.photo_call(call),
            "PUT /api/profile" => people.present(id, named(&call.body)?).map_err(conflict)?,
            "PUT /api/profile/photo" => {
                let (bytes, kind) = pictured(&call.body)?;
                people.portray(id, Some((&bytes, kind))).map_err(conflict)?;
            }
            "DELETE /api/profile/photo" => people.portray(id, None).map_err(conflict)?,
            "PUT /api/profile/email" => people
                .set_email(id, &mailed(&call.body)?)
                .map_err(conflict)?,
            _ => {}
        }
        Ok(mine(people, call.person))
    }
}

#[cfg(test)]
mod tests;
