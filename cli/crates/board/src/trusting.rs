use crate::asks::{allowance, meant};
use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::lasting::{scope, shown};
use crate::machine::now;
use crate::people::Person;
use crate::projects::Project;
use crate::routes::{Call, Refused, Told, refuse};
use crate::trust::{self, FULL, Maker, Rule, TOO_FEW};
use crate::value::{figure, object, string, text};
use access::Role;
use json::Value;

const ID: usize = 36;
const COMPANY: &str = "sso:";
const ONLY_OPERATORS: &str = "only an operator may make a rule; accept this one instead";
const NOT_LASTING: &str = "this cannot become a rule; accept it instead";
const NOT_YOURS: &str = "your rules cover only the tasks you own; accept this one instead";

fn uuid(given: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_hexdigit() || byte == b'-';
    given.len() == ID && given.bytes().all(plain)
}

pub fn named(body: &Value) -> Vec<(&'static str, String)> {
    let field = |name: &'static str| {
        let id = Some(text(body, name)).filter(|id| uuid(id));
        (name, id.unwrap_or_default().to_string())
    };
    vec![field("project"), field("rule")]
}

fn owns(card: &Card, id: &str) -> bool {
    let owner = card.0.get("owner");
    !id.is_empty() && owner.is_some_and(|owner| text(owner, "id") == id)
}

impl Flow {
    pub(crate) fn role_now(&self, (id, role): (&str, Role)) -> Option<Role> {
        let members = self.people.all();
        if let Some(member) = members.iter().find(|member| member.name == id) {
            return member.active.then_some(member.role.min(role));
        }
        let company =
            || id.starts_with(COMPANY) && !self.people.barred().iter().any(|each| each == id);
        (role == Role::Owner || company()).then_some(role)
    }

    fn reaches(&self, by: &Maker, card: &Card) -> bool {
        self.role_now((&by.id, by.role)).is_some_and(|role| {
            role >= Role::Admin || (role >= Role::Operator && owns(card, &by.id))
        })
    }

    fn squad(&self, card: &Card) -> Option<Project> {
        self.projects.of(card)
    }

    pub(crate) fn trusted(&self, card: &Card, (asked, ask): (i64, &Value)) -> bool {
        let (Some(scope), Some(squad)) = (scope(ask), self.squad(card)) else {
            return false;
        };
        let rules = trust::rules(&self.data, squad.text("id")).unwrap_or_default();
        let mut same = rules.iter().filter(|rule| rule.scope == scope);
        let Some(rule) = same.find(|rule| self.reaches(&rule.by, card)) else {
            self.offered(card, (squad.text("id"), scope), ask);
            return false;
        };
        if !self.runner.answer(card.id(), asked, allowance(true)) {
            return false;
        }
        let item = text(ask, "id");
        self.store.edit(card.id(), |card| {
            card.mark(item, "answered", Some("Accepted by a rule"))
        });
        let about = [
            ("tool", text(ask, "tool")),
            ("project", squad.text("id")),
            ("rule", &rule.id),
        ];
        self.did(card.id(), "approve", &about);
        true
    }

    fn offered(&self, card: &Card, (squad, scope): (&str, &str), ask: &Value) {
        let tallies = trust::tallies(&self.data, (squad, now()), scope).unwrap_or_default();
        let fit = tallies.iter().filter(|tally| self.reaches(&tally.by, card));
        let by: Vec<Value> = fit
            .map(|tally| {
                let times = figure(tally.times.len() as u64);
                object(vec![("id", string(&tally.by.id)), ("times", times)])
            })
            .collect();
        let Some(action) = shown(scope).filter(|_| !by.is_empty()) else {
            return;
        };
        let offer = object(vec![("action", string(action)), ("by", Value::Array(by))]);
        let item = text(ask, "id").to_string();
        self.store.edit(card.id(), |card| {
            card.items_with(|items| {
                let mut asks = items.iter_mut().rev();
                if let Some(ask) = asks.find(|each| text(each, "id") == item) {
                    crate::value::set(ask, "trusted", offer);
                }
            });
        });
    }

    pub(crate) fn weighed(&self, by: &Person, card: &Card, (ask, choice): (&Value, &str)) {
        let Some(squad) = self.squad(card) else {
            return;
        };
        let squad = squad.text("id");
        let _ = match (choice, scope(ask)) {
            ("no" | "instead", _) => trust::dismissed(&self.data, squad, text(ask, "always")),
            ("yes" | "always", Some(scope)) if by.is_at_least(Role::Operator) => {
                trust::accepted(&self.data, (squad, now()), by, scope)
            }
            _ => Ok(()),
        };
    }

    pub(crate) fn ruled(
        &self,
        by: &Person,
        id: &str,
        (asked, item): (i64, &str),
    ) -> Result<(), Refused> {
        if !by.is_at_least(Role::Operator) {
            return Err(refuse(403, ONLY_OPERATORS));
        }
        let card = self.card(id).map_err(|why| Refused(404, why))?;
        let ask = meant(&card, asked, item).map_err(|why| refuse(409, why))?;
        let found = scope(ask).zip(self.squad(&card));
        let (scope, squad) = found.ok_or_else(|| refuse(400, NOT_LASTING))?;
        let maker = Maker::from(by);
        if !self.reaches(&maker, &card) {
            return Err(refuse(403, NOT_YOURS));
        }
        let squad = squad.text("id");
        let rule = Rule {
            id: self.random.uuid(),
            scope: scope.to_string(),
            by: maker,
            at: now(),
        };
        let made = rule.id.clone();
        trust::make(&self.data, squad, rule).map_err(|why| match why.as_str() {
            TOO_FEW | FULL => Refused(400, why),
            _ => Refused(500, why),
        })?;
        let body = object(vec![
            ("choice", string("rule")),
            ("item", string(text(ask, "id"))),
        ]);
        if let Err(why) = self.answer(by, id, asked, &body) {
            trust::remove(&self.data, squad, &made)?;
            return Err(Refused(409, why));
        }
        let about = [
            ("tool", text(ask, "tool")),
            ("task", id),
            ("project", squad),
            ("rule", &made),
        ];
        (self.noted)(by, "approve", &about);
        Ok(())
    }
}

impl Board {
    fn ruling(&self, squad: &str) -> Result<Vec<Rule>, Refused> {
        trust::rules(&self.flow.data, squad).map_err(|why| Refused(500, why))
    }

    fn rules_seen(&self, person: &Person) -> Told {
        let mut all = Vec::new();
        for squad in self.flow.projects.all() {
            for rule in self.ruling(squad.text("id"))? {
                if !person.is_at_least(Role::Admin) && rule.by.id != person.id {
                    continue;
                }
                let standing = self.flow.role_now((&rule.by.id, rule.by.role));
                let by = vec![("id", string(&rule.by.id)), ("name", string(&rule.by.name))];
                all.push(object(vec![
                    ("id", string(&rule.id)),
                    ("project", string(squad.text("id"))),
                    ("squad", string(squad.text("name"))),
                    ("action", string(shown(&rule.scope).unwrap_or_default())),
                    ("by", object(by)),
                    ("at", figure(rule.at)),
                    ("whole", Value::Bool(standing >= Some(Role::Admin))),
                    ("active", Value::Bool(standing >= Some(Role::Operator))),
                ]));
            }
        }
        Ok(object(vec![("rules", Value::Array(all))]))
    }

    pub(crate) fn rules_call(&self, call: &Call) -> Told {
        if call.route == "GET /api/rules" {
            return self.rules_seen(call.person);
        }
        let (squad, id) = (text(&call.body, "project"), text(&call.body, "rule"));
        if !uuid(squad) || !uuid(id) {
            return Err(refuse(400, "name the squad and the rule to remove"));
        }
        let rules = self.ruling(squad)?;
        let mine = |rule: &&Rule| {
            rule.id == id && (call.person.is_at_least(Role::Admin) || rule.by.id == call.person.id)
        };
        if !rules.iter().any(|rule| mine(&rule)) {
            return Err(refuse(404, "that rule was already removed"));
        }
        trust::remove(&self.flow.data, squad, id).map_err(|why| Refused(500, why))?;
        self.rules_seen(call.person)
    }
}

#[cfg(test)]
mod tests;
