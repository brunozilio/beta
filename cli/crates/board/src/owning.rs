use crate::board::Board;
use crate::bounds;
use crate::owners::{Allowed, Owner};
use crate::people::Person;
use crate::routes::{Call, Told, dialog, refuse};
use crate::value::{object, said, set, string};
use crate::web::asked;
use access::Role;
use json::Value;

const LONGEST: usize = 2_000;

impl Board {
    fn language(&self, call: &Call) -> String {
        let given = asked(call.query, "language").unwrap_or_default();
        let plain = !given.is_empty() && given.chars().all(char::is_alphabetic);
        if plain { given } else { "en".to_string() }
    }

    pub(crate) fn allowed(&self, person: &Person) -> Result<Value, String> {
        let sandboxed = self.settings().sandboxed;
        let owner = Owner::from(person);
        let mut told = Allowed::load(&self.flow.data)?
            .to(&owner, sandboxed)
            .value();
        set(&mut told, "sandboxed", Value::Bool(sandboxed));
        set(&mut told, "own", Value::Bool(!owner.runs_it));
        set(&mut told, "asks", self.asks(person)?);
        Ok(told)
    }

    fn accounts_of(&self, call: &Call) -> Told {
        let language = self.language(call);
        let wanted = (language.as_str(), asked(call.query, "listed").is_some());
        let home = &self.flow.delivery.home;
        if asked(call.query, "of").as_deref() == Some("server") {
            if asked(call.query, "fresh").is_some() {
                self.accounts.forget("");
            }
            return match call.person.is_at_least(Role::Admin) {
                true => Ok(self.accounts.read(home, wanted, None)?),
                false => Err(refuse(
                    403,
                    "only an administrator sees the server's accounts",
                )),
            };
        }
        let owner = Owner::from(call.person);
        let lent = self.flow.lent(&owner)?;
        let person = lent.as_deref().map(|lent| (owner.id.as_str(), lent));
        Ok(self.accounts.read(home, wanted, person)?)
    }

    fn mine_call(&self, call: &Call) -> Told {
        let owner = Owner::from(call.person);
        if owner.runs_it {
            return Err(refuse(
                400,
                "your accounts are the server's; use the console",
            ));
        }
        let console = self.mine.opened(&owner)?;
        match call.route {
            "POST /api/mine" => {
                let words = said(call.body.get("text")).trim().to_string();
                bounds::short(&words, LONGEST).map_err(|why| refuse(400, &why))?;
                if !words.starts_with('/') {
                    return Err(refuse(400, "type a command first"));
                }
                if console.starting() {
                    let why = "the console is still starting; wait a moment";
                    return Err(refuse(400, why));
                }
                console.forget();
                console.run("medium", &words)?;
            }
            "POST /api/mine/dialog" => {
                let given = dialog(&call.body)?;
                if !console.reply(given.0, given.1) {
                    return Err(refuse(409, "that dialog is no longer open"));
                }
            }
            "POST /api/mine/stop" => {
                console.interrupt();
            }
            _ => {}
        }
        Ok(console.card("medium").0)
    }

    fn permitted(&self, call: &Call) -> Told {
        if call.route.starts_with("PUT ") {
            Allowed::keep(&self.flow.data, &call.body)?;
            self.accounts.forget_all();
            self.flow.renewed(None);
            self.mine.renewed();
            self.listeners
                .tell(object(vec![("permissions", string("changed"))]));
        }
        let mut told = Allowed::load(&self.flow.data)?.value();
        let sandboxed = Value::Bool(self.settings().sandboxed);
        set(&mut told, "sandboxed", sandboxed);
        Ok(told)
    }

    pub(crate) fn own_call(&self, call: &Call) -> Told {
        match call.route {
            "GET /api/accounts" => self.accounts_of(call),
            "GET /api/permissions" | "PUT /api/permissions" => self.permitted(call),
            _ => self.mine_call(call),
        }
    }
}
