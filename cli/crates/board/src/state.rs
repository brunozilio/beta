use crate::board::Board;
use crate::card::Card;
use crate::console::offered;
use crate::images;
use crate::moding;
use crate::opinion::ordered;
use crate::owners::{Allowed, Owner};
use crate::people::Person;
use crate::projects::Project;
use crate::routes::{Call, Told, effort, refuse};
use crate::settings::{Settings, own_choice, own_review, own_tiers};
use crate::speaking;
use crate::tiers;
use crate::titles;
use crate::value::{holds, object, said, set, string, text};
use access::Role;
use json::Value;

fn known(settings: &Settings, models: &[String], given: &str) -> bool {
    let listing = models.len() <= settings.models.len() && given.contains(':');
    offered(given) && (listing || models.iter().any(|model| model == given))
}

impl Board {
    fn models(&self, settings: &Settings, owner: &Owner) -> Vec<String> {
        let mut models = self.mine.models(owner);
        let allowed = Allowed::load(&self.flow.data);
        let shared = allowed.is_ok_and(|allowed| allowed.to(owner, true).shared);
        let lent = shared.then(|| [self.console.models(), settings.models.clone()].concat());
        for model in lent.unwrap_or_default() {
            if !models.contains(&model) {
                models.push(model);
            }
        }
        models.retain(|model| offered(model));
        models
    }

    pub(crate) fn chosen_model(&self, person: &Person, given: &str) -> String {
        let settings = self.settings_of(person);
        let models = self.models(&settings, &Owner::from(person));
        match known(&settings, &models, given) && given != settings.model {
            true => given.to_string(),
            false => String::new(),
        }
    }

    pub(crate) fn readers(&self, card: &Card, person: &Person) -> Vec<String> {
        let settings = self.settings();
        let owner = Owner::of(card).unwrap_or_else(|| Owner::from(person));
        let own = match owner.runs_it {
            true => String::new(),
            false => own_review(&owner.folder(&self.flow.delivery.home)),
        };
        let current = match card.text("model") {
            "" => self.flow.default_model(card),
            model => model.to_string(),
        };
        let task = card.0.get("tiers").and_then(|tiers| tiers.get("review"));
        let task = task.map_or("", |review| text(review, "model"));
        let chosen = [task, &own, &settings.review];
        let chosen = chosen.into_iter().find(|model| !model.is_empty());
        ordered(
            self.models(&settings, &owner),
            &current,
            chosen.unwrap_or(""),
        )
    }

    pub(crate) fn chosen_tiers(&self, person: &Person, given: &Value) -> Value {
        let settings = self.settings_of(person);
        let models = self.models(&settings, &Owner::from(person));
        tiers::read(given, |model| known(&settings, &models, model))
    }

    fn settings_of(&self, person: &Person) -> Settings {
        let mut settings = self.settings();
        let owner = Owner::from(person);
        if owner.runs_it {
            return settings;
        }
        let folder = owner.folder(&self.flow.delivery.home);
        let (model, effort) = own_choice(&folder);
        tiers::laid(&own_tiers(&folder), &mut settings.tiers);
        if !model.is_empty() {
            settings.model = model;
        }
        if !effort.is_empty() {
            settings.effort = effort;
        }
        settings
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
            let mut shown = project.0;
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

    pub(crate) fn state(&self, person: &Person) -> Result<Value, String> {
        let settings = self.settings_of(person);
        let cards = self.flow.store.all().into_iter();
        let cards = cards.filter(|card| person.sees(card)).map(|card| card.0);
        let (jira, github) = self.connected(&settings);
        let connections = object(vec![
            ("jira", string(jira)),
            ("github", string(github)),
            ("jiraConfigured", Value::Bool(settings.jira.is_some())),
            ("jql", string(&settings.jql)),
        ]);
        let console = match person.is_at_least(Role::Admin) {
            true => self.console.card(&settings.effort).0,
            false => Value::Null,
        };
        let models = self.models(&settings, &Owner::from(person));
        let models = models.iter().map(string).collect();
        let (squad, squads) = self.squad_of(person)?;
        Ok(object(vec![
            ("name", string(sys::brand::name())),
            ("allowed", self.allowed(person)?),
            ("cards", Value::Array(cards.collect())),
            ("projects", self.projects(person)),
            ("people", self.drawn(person)),
            ("workspace", string(self.workspace.to_string_lossy())),
            ("model", string(&settings.model)),
            ("models", Value::Array(models)),
            ("effort", string(&settings.effort)),
            ("tiers", settings.tiers.clone()),
            ("connections", connections),
            ("skills", Value::Array(Vec::new())),
            ("menu", self.console.menu()),
            ("mentions", self.console.mentions()),
            ("console", console),
            ("role", string(person.role.name())),
            ("squad", squad),
            ("squads", squads),
        ]))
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
        let model = self.chosen_model(call.person, text(body, "model"));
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
