use crate::board::Board;
use crate::granting;
use crate::machine::now;
use crate::owners::Owner;
use crate::people::Person;
use crate::routes::{Call, Told, refuse};
use crate::value::{holds, list, object, string, text};
use access::Role;
use json::Value;

const OVER: &str = "that request was answered or asked again; look at the inbox again";

impl Board {
    pub(crate) fn asks(&self, person: &Person) -> Result<Value, String> {
        let decides = person.is_at_least(Role::Admin);
        let enters = |who: &str| self.flow.role_now((who, Role::Operator)).is_some();
        granting::shown(&self.flow.data, person, decides, enters)
    }

    fn asks_for(&self, call: &Call) -> Result<(), crate::routes::Refused> {
        let owner = Owner::from(call.person);
        if owner.manages {
            return Err(refuse(400, "you may connect it now; no approval is needed"));
        }
        if !self.flow.lender().allowed(&owner)?.tools {
            let why = "connecting your own tools is off on this server; ask an administrator";
            return Err(refuse(403, why));
        }
        let lent = self.flow.lent(&owner)?;
        let person = lent.as_deref().map(|lent| (owner.id.as_str(), lent));
        let home = &self.flow.delivery.home;
        let known = self.accounts.read(home, ("en", true), person)?;
        let (tool, url) = (text(&call.body, "tool"), text(&call.body, "url"));
        let wanted = granting::wanted(list(&known, "catalog"), tool, url);
        let wanted = wanted.map_err(|why| refuse(400, &why))?;
        Ok(granting::ask(&self.flow.data, call.person, wanted, now())?)
    }

    fn decides(&self, call: &Call) -> Result<(), crate::routes::Refused> {
        let approves = match text(&call.body, "act") {
            "approve" => true,
            "deny" => false,
            _ => return Err(refuse(400, "send act as approve or deny")),
        };
        let which = (text(&call.body, "id"), call.person.id.as_str());
        let changes = holds(call.body.get("changes"));
        let done = granting::decide(&self.flow.data, which, (approves, changes))?;
        let who = done.ok_or_else(|| refuse(409, OVER))?;
        if approves {
            self.accounts.forget(&who);
            self.flow.renewed(Some(&who));
            self.mine.renewed();
        }
        Ok(())
    }

    pub(crate) fn tools_call(&self, call: &Call) -> Told {
        match call.route {
            "POST /api/tools" => self.asks_for(call)?,
            "PUT /api/tools" => self.decides(call)?,
            _ => {}
        }
        if !call.route.starts_with("GET ") {
            let answered = Value::Bool(call.route.starts_with("PUT "));
            let news = vec![("permissions", string("changed")), ("accounts", answered)];
            self.listeners.tell(object(news));
        }
        Ok(object(vec![("asks", self.asks(call.person)?)]))
    }
}

#[cfg(test)]
mod tests;
