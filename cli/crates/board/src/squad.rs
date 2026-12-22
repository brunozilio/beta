use crate::board::Board;
use crate::git;
use crate::people::Person;
use crate::projects::Project;
use crate::routes::{Call, Refused, Told, refuse};
use crate::store::write_whole;
use crate::taskcalls::ranked;
use crate::value::{object, string};
use crate::web::asked;
use json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

const FILE: &str = "squads.json";
const ID: usize = 36;

static HELD: Mutex<()> = Mutex::new(());

fn load(file: &Path) -> Result<Value, String> {
    let unread = |why: String| format!("cannot read {}: {why}; fix or remove it", file.display());
    match fs::read_to_string(file) {
        Ok(read) => match json::parse(&read).map_err(unread)? {
            all @ Value::Object(_) => Ok(all),
            _ => Err(unread("it is not an object".to_string())),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Value::Object(Vec::new())),
        Err(error) => Err(unread(error.to_string())),
    }
}

pub fn kept(data: &Path, person: &str) -> Result<String, String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let all = load(&data.join(FILE))?;
    Ok(all.get(person).and_then(Value::as_str).unwrap_or("").into())
}

pub fn keep(data: &Path, person: &str, squad: &str) -> Result<(), String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let file = data.join(FILE);
    let mut all = load(&file)?;
    if let Value::Object(people) = &mut all {
        people.retain(|(each, _)| each != person);
        people.push((person.to_string(), string(squad)));
    }
    write_whole(&file, &all.to_json())
}

pub fn chosen(given: &Value) -> Result<&str, String> {
    let id = given.get("id").and_then(Value::as_str).unwrap_or_default();
    let plain = |byte: u8| byte.is_ascii_hexdigit() || byte == b'-';
    match id.len() == ID && id.bytes().all(plain) {
        true => Ok(id),
        false => Err("send the id of the squad to switch to".to_string()),
    }
}

pub fn current(squads: &[(String, String)], kept: &str) -> String {
    let found = squads.iter().find(|(id, _)| id == kept);
    found
        .or(squads.first())
        .map_or(String::new(), |(id, _)| id.clone())
}

impl Board {
    fn squads(&self, person: &Person) -> Vec<(String, String)> {
        let all = self.flow.projects.all().into_iter();
        let found = all.filter(|project| person.finds(project));
        let each = |project: Project| (project.text("id").to_string(), project.text("name").into());
        found.map(each).collect()
    }

    pub fn squads_seen(&self, person: &Person) -> Value {
        let found = self.squad_of(person);
        found.map_or(Value::Array(Vec::new()), |(_, squads)| squads)
    }

    pub(crate) fn squad_of(&self, person: &Person) -> Result<(Value, Value), String> {
        let squads = self.squads(person);
        let kept = kept(&self.flow.data, &person.id)?;
        let listed = squads
            .iter()
            .map(|(id, name)| object(vec![("id", string(id)), ("name", string(name))]));
        let listed = Value::Array(listed.collect());
        Ok((string(current(&squads, &kept)), listed))
    }

    pub(crate) fn squad_call(&self, call: &Call) -> Told {
        let id = chosen(&call.body).map_err(|why| refuse(400, &why))?;
        let squads = self.squads(call.person);
        if !squads.iter().any(|(each, _)| each == id) {
            let why = "that squad no longer exists or is not yours; choose another";
            return Err(refuse(400, why));
        }
        keep(&self.flow.data, &call.person.id, id).map_err(|why| Refused(500, why))?;
        Ok(object(vec![("squad", string(id))]))
    }

    pub(crate) fn squad_files(&self, call: &Call) -> Told {
        let (current, _) = self
            .squad_of(call.person)
            .map_err(|why| Refused(500, why))?;
        let project = current.as_str().and_then(|id| self.flow.projects.get(id));
        let repos = project.map(|project| project.repositories());
        let each = |repo: &git::Repository| {
            let listed = git::files(&self.flow.programs, Path::new(&repo.path));
            let named = listed
                .into_iter()
                .map(|path| format!("{}/{path}", repo.name));
            named.collect::<Vec<_>>()
        };
        let listed = repos.unwrap_or_default().iter().flat_map(each).collect();
        let query = asked(call.query, "q").unwrap_or_default();
        Ok(object(vec![(
            "files",
            Value::Array(ranked(listed, &query)),
        )]))
    }
}

#[cfg(test)]
mod tests;
