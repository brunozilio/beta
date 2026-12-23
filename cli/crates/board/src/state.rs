use crate::board::Board;
use crate::card::Card;
use crate::console::offered;
use crate::glimpse::glimpse;
use crate::images;
use crate::leading::{Led, built};
use crate::moding;
use crate::notes::hidden;
use crate::opinion::ordered;
use crate::owners::{Allowed, Owner};
use crate::people::Person;
use crate::projects::Project;
use crate::reviewing::review_choice;
use crate::routes::{Call, Refused, Told, effort, refuse};
use crate::serving::NO_MODEL;
use crate::settings::Settings;
use crate::speaking;
use crate::tiers;
use crate::titles;
use crate::value::{holds, object, said, set, string, text};
use access::Role;
use json::Value;
use sdk::settings::DEFAULT_EFFORT;
use std::collections::HashSet;

struct Known {
    models: Vec<String>,
    listing: bool,
}

impl Known {
    fn has(&self, given: &str) -> bool {
        let listed = || self.models.iter().any(|model| model == given);
        offered(given) && (listed() || (self.listing && given.contains(':')))
    }
}

impl Board {
    pub fn sized(&self, smalls: impl IntoIterator<Item = (String, String)>) {
        let all = smalls.into_iter();
        let all = all.map(|(provider, model)| (provider, string(model)));
        let _ = self.smalls.set(Value::Object(all.collect()));
    }

    fn known(&self, owner: &Owner) -> Known {
        let mut models = self.mine.models(owner);
        let mut listing = models.is_empty() && self.mine.connects(owner);
        let allowed = Allowed::load(&self.flow.data);
        if allowed.is_ok_and(|allowed| allowed.to(owner, true).shared) {
            let lent = self.console.models();
            listing |= lent.is_empty();
            models.extend(lent);
        }
        let mut seen = HashSet::new();
        models.retain(|model| offered(model) && seen.insert(model.clone()));
        Known { models, listing }
    }

    pub(crate) fn models_for(&self, person: &Person) -> Vec<String> {
        self.known(&Owner::from(person)).models
    }

    pub(crate) fn chosen_model(&self, person: &Person, given: &str) -> Result<String, Refused> {
        match given {
            "" => Err(refuse(400, NO_MODEL)),
            given if self.known(&Owner::from(person)).has(given) => Ok(given.to_string()),
            given => Err(refuse(
                400,
                &format!("{given} is not offered by a connected account; choose another model"),
            )),
        }
    }

    pub(crate) fn readers(&self, card: &Card, person: &Person) -> Vec<String> {
        let owner = Owner::of(card).unwrap_or_else(|| Owner::from(person));
        let current = Led::of(card, built(card)).model;
        ordered(self.known(&owner).models, &current, review_choice(card))
    }

    pub(crate) fn chosen_tiers(&self, person: &Person, given: &Value) -> Value {
        let known = self.known(&Owner::from(person));
        tiers::read(given, |model| known.has(model))
    }

    fn projects(&self, person: &Person) -> Value {
        let each = |project: Project| {
            let repos = project.repositories().into_iter().map(|repo| {
                object(vec![
                    ("name", string(repo.name)),
                    ("path", string(repo.path)),
                ])
            });
            let repos = Value::Array(repos.collect());
            let mut shown = hidden(project.0);
            let own = holds(shown.get("owner"));
            if !own && !person.is_at_least(Role::Admin) {
                set(&mut shown, "context", string(""));
            }
            set(&mut shown, "repos", repos);
            shown
        };
        let all = self.flow.projects.all().into_iter();
        let found = all.filter(|project| person.finds(project));
        Value::Array(found.map(each).collect())
    }

    pub(crate) fn connections(&self, settings: &Settings) -> Value {
        let (jira, github) = self.connected(settings);
        object(vec![
            ("jira", string(jira)),
            ("github", string(github)),
            ("jiraConfigured", Value::Bool(settings.jira.is_some())),
            ("jql", string(&settings.jql)),
        ])
    }

    fn cards(&self, person: &Person, brief: bool) -> Value {
        self.flow.store.look(|cards| {
            let mut seen: Vec<&Card> = cards.iter().filter(|card| person.sees(card)).collect();
            seen.sort_by(|one, two| two.updated().total_cmp(&one.updated()));
            let each = |card: &Card| match brief {
                true => glimpse(&card.0),
                false => card.0.clone(),
            };
            Value::Array(seen.into_iter().map(each).collect())
        })
    }

    pub(crate) fn state(&self, person: &Person, brief: bool) -> Result<Value, String> {
        let settings = self.settings();
        let console = match person.is_at_least(Role::Admin) {
            true => self.console.card(&settings.effort).0,
            false => Value::Null,
        };
        let known = self.known(&Owner::from(person));
        let models = known.models.iter().map(string).collect();
        let (squad, squads) = self.squad_of(person)?;
        let mut told = object(vec![
            ("name", string(sys::brand::name())),
            ("allowed", self.allowed(person)?),
            ("cards", self.cards(person, brief)),
            ("projects", self.projects(person)),
            ("people", self.drawn(person)),
            ("workspace", string(self.workspace.to_string_lossy())),
            ("models", Value::Array(models)),
            ("listing", Value::Bool(known.listing)),
            ("smalls", self.smalls.get().cloned().unwrap_or(Value::Null)),
            ("effort", string(DEFAULT_EFFORT)),
            ("connections", self.connections(&settings)),
            ("skills", Value::Array(Vec::new())),
            ("menu", self.console.menu()),
            ("mentions", self.console.mentions()),
            ("console", console),
            ("role", string(person.role.name())),
            ("squad", squad),
            ("squads", squads),
            ("lanes", self.flow.lanes_told()),
        ]);
        for (name, value) in self.versioned() {
            set(&mut told, name, value);
        }
        Ok(told)
    }

    pub(crate) fn made(&self, call: &Call) -> Told {
        let body = &call.body;
        let rest = said(body.get("description"));
        let named = titles::named(said(body.get("title")).trim(), &rest);
        if named.title.is_empty() {
            return Err(refuse(400, "write what the task is about"));
        }
        let project = said(body.get("project"));
        let found = self.flow.projects.get(&project);
        if !project.is_empty() && !found.is_some_and(|found| call.person.finds(&found)) {
            let why = "that project no longer exists; choose another";
            return Err(refuse(400, why));
        }
        let model = self.chosen_model(call.person, text(body, "model"))?;
        let mut fields = vec![
            ("title", string(named.title)),
            ("description", string(named.description)),
            (titles::BY, string(named.by)),
            ("project", string(project)),
            ("model", string(model)),
        ];
        let tiers = body.get("tiers");
        let tiers = tiers.map(|given| self.chosen_tiers(call.person, given));
        fields.extend(tiers.map(|tiers| ("tiers", tiers)));
        fields.extend(speaking::of(call.query).map(|code| (speaking::FIELD, string(code))));
        fields.extend(moding::started(body, self.flow.sandboxed()));
        fields.extend(effort(body).map(|effort| ("effort", string(effort))));
        let id = self.flow.random.uuid();
        let given = images::read(body).map_err(|why| refuse(400, &why))?;
        if !given.is_empty() {
            let shelf = (self.flow.data.as_path(), id.as_str());
            let names = images::keep(shelf, self.flow.random.as_ref(), &given)?;
            fields.push(("images", images::named(&names)));
        }
        let mut card = Card::blank(&id, fields);
        call.person.takes(&mut card);
        let card = self.flow.store.add(card, true);
        self.flow.runner.acting(card.id(), call.person);
        self.flow.titled(card.id());
        if holds(body.get("start")) {
            self.flow.start(card.id(), (String::new(), true));
        }
        Ok(card.0)
    }
}
