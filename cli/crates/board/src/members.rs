use crate::board::Board;
use crate::people::Person;
use crate::profiles::{photo_of, shown};
use crate::roster::Known;
use crate::routes::{Call, Refused, Told, refuse};
use crate::value::{figure, object, string, text};
use access::{Member, People, Profile, Role};
use json::Value;

const SIGNED: &str = "sso:";
const LONGEST: usize = 64;
const LONGEST_ID: usize = 200;
const ROLES: [Role; 4] = [Role::Viewer, Role::Approver, Role::Operator, Role::Admin];
const COMPANY: &str =
    "people who sign in with the company account get their role from its groups; change it there";
const YOURSELF: &str = "you cannot change your own access; ask another administrator";
const OWNER: &str = "the owner enters with this computer's key and cannot be changed here";

struct Row<'a> {
    id: &'a str,
    name: &'a str,
    from: &'static str,
    role: Option<Role>,
    active: Option<bool>,
    signs: Vec<&'static str>,
    passkeys: usize,
}

impl Row<'_> {
    fn value(&self, me: &Person, profiles: &[Profile], seen: &[(String, u64)]) -> Value {
        let role = self.role.map_or(Value::Null, |role| string(role.name()));
        let active = self.active.map_or(Value::Null, Value::Bool);
        let seen = seen.iter().find(|(id, _)| id == self.id);
        let signs = self.signs.iter().map(|each| string(*each)).collect();
        object(vec![
            ("id", string(self.id)),
            ("name", string(self.name)),
            ("shown", string(shown(profiles, self.id, self.name))),
            ("photo", photo_of(profiles, self.id)),
            ("from", string(self.from)),
            ("role", role),
            ("active", active),
            ("seen", figure(seen.map_or(0, |(_, at)| at * 1000))),
            ("signs", Value::Array(signs)),
            ("passkeys", figure(self.passkeys as u64)),
            ("you", Value::Bool(self.id == me.id)),
        ])
    }
}

fn kept(member: &Member) -> Row<'_> {
    let password = member.password.then_some("password");
    let passkey = (member.passkeys > 0).then_some("passkey");
    Row {
        id: &member.name,
        name: &member.name,
        from: "people",
        role: Some(member.role),
        active: Some(member.active),
        signs: password.into_iter().chain(passkey).collect(),
        passkeys: member.passkeys,
    }
}

fn company<'a>(known: &'a Known, me: &Person, barred: &[String]) -> Row<'a> {
    Row {
        id: &known.id,
        name: &known.name,
        from: "sso",
        role: (known.id == me.id).then_some(me.role),
        active: Some(!barred.contains(&known.id)),
        signs: vec!["sso"],
        passkeys: 0,
    }
}

pub(crate) fn listed(people: &dyn People, met: &[Known], me: &Person) -> Value {
    let members = people.all();
    let mut rows: Vec<Row> = members.iter().map(kept).collect();
    let signed = met.iter().filter(|each| each.id.starts_with(SIGNED));
    let barred = people.barred();
    rows.extend(signed.map(|each| company(each, me, &barred)));
    if !rows.iter().any(|row| row.id == me.id) {
        rows.push(Row {
            id: &me.id,
            name: &me.name,
            from: if me.role == Role::Owner {
                "owner"
            } else {
                "sso"
            },
            role: Some(me.role),
            active: None,
            signs: Vec::new(),
            passkeys: 0,
        });
    }
    let profiles = people.profiles();
    let seen = people.seen();
    let drawn = rows.iter().map(|row| row.value(me, &profiles, &seen));
    let drawn = drawn.collect();
    object(vec![("people", Value::Array(drawn))])
}

fn role(body: &Value) -> Result<Role, Refused> {
    let wanted = text(body, "role");
    let found = ROLES.into_iter().find(|role| role.name() == wanted);
    found.ok_or_else(|| refuse(400, "choose viewer, approver, operator or admin"))
}

fn named(body: &Value) -> Result<&str, Refused> {
    let name = text(body, "name").trim();
    let most = match name.starts_with(SIGNED) {
        true => LONGEST_ID,
        false => LONGEST,
    };
    match !name.is_empty() && name.chars().count() <= most {
        true => Ok(name),
        false => Err(refuse(400, "write the person's name, up to 64 characters")),
    }
}

fn conflict(why: String) -> Refused {
    Refused(409, why)
}

fn other<'a>(
    (people, met): (&dyn People, &[Known]),
    me: &Person,
    body: &'a Value,
) -> Result<&'a str, Refused> {
    let name = named(body)?;
    if name == me.id {
        return Err(refuse(403, YOURSELF));
    }
    if name == Role::Owner.name() {
        return Err(conflict(OWNER.to_string()));
    }
    let barred = || people.barred().iter().any(|each| each == name);
    let known = match name.starts_with(SIGNED) {
        true => met.iter().any(|each| each.id == name) || barred(),
        false => people.all().iter().any(|each| each.name == name),
    };
    match known {
        true => Ok(name),
        false => Err(refuse(404, "nobody by that name has access here")),
    }
}

pub(crate) fn changed(
    (people, met): (&dyn People, &[Known]),
    me: &Person,
    body: &Value,
) -> Result<(), Refused> {
    let name = other((people, met), me, body)?;
    if name.starts_with(SIGNED) && body.get("role").is_some() {
        return Err(conflict(COMPANY.to_string()));
    }
    match (body.get("role"), body.get("active")) {
        (Some(_), None) => people.assign(name, role(body)?).map_err(conflict),
        (None, Some(Value::Bool(active))) => people.admit(name, *active).map_err(conflict),
        _ => Err(refuse(
            400,
            "change either the role or whether the access is active",
        )),
    }
}

pub(crate) fn invited(people: &dyn People, body: &Value) -> Told {
    let (name, role) = (named(body)?, role(body)?);
    if name.starts_with(SIGNED) {
        return Err(conflict(COMPANY.to_string()));
    }
    if name == Role::Owner.name() || people.all().iter().any(|each| each.name == name) {
        return Err(conflict(format!("{name} already has access")));
    }
    let key = people.invite(name, role).map_err(conflict)?;
    Ok(object(vec![("name", string(name)), ("key", string(key))]))
}

impl Board {
    pub(crate) fn people_call(&self, call: &Call) -> Told {
        let people = self.people.as_ref();
        let met = self.flow.roster.all();
        match call.route {
            "POST /api/people" => return invited(people, &call.body),
            "PUT /api/people" => changed((people, &met), call.person, &call.body)?,
            "DELETE /api/people" => {
                let name = other((people, &met), call.person, &call.body)?;
                people.remove(name).map_err(conflict)?;
                self.flow.roster.forget(name)?;
            }
            _ => {}
        }
        Ok(listed(people, &self.flow.roster.all(), call.person))
    }
}

#[cfg(test)]
mod tests;
