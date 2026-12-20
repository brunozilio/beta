use crate::board::Board;
use crate::card::Card;
use crate::folders;
use crate::people::Person;
use crate::projects::Project;
use crate::routes::{Call, Told, effort, refuse};
use crate::settings::Settings;
use crate::value::{cut, holds, object, said, set, string, text};
use access::Role;
use json::Value;

impl Board {
    fn models(&self, settings: &Settings) -> Vec<String> {
        let mut models = self.console.models();
        for model in &settings.models {
            if !models.contains(model) {
                models.push(model.clone());
            }
        }
        models
    }

    pub(crate) fn chosen_model(&self, settings: &Settings, given: &str) -> String {
        let listing = self.console.models().is_empty() && given.contains(':');
        let known = listing || self.models(settings).iter().any(|model| model == given);
        match known && given != settings.model {
            true => given.to_string(),
            false => String::new(),
        }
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
            if !person.is_at_least(Role::Admin) {
                set(&mut shown, "context", string(""));
            }
            set(&mut shown, "repos", repos);
            shown
        };
        Value::Array(self.flow.projects.all().into_iter().map(each).collect())
    }

    pub(crate) fn state(&self, person: &Person) -> Value {
        let settings = self.settings();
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
        let models = self.models(&settings).iter().map(string).collect();
        object(vec![
            ("name", string(sys::brand::name())),
            ("cards", Value::Array(cards.collect())),
            ("projects", self.projects(person)),
            ("workspace", string(self.workspace.to_string_lossy())),
            ("model", string(&settings.model)),
            ("models", Value::Array(models)),
            ("effort", string(&settings.effort)),
            ("connections", connections),
            ("skills", Value::Array(Vec::new())),
            (
                "picker",
                Value::Bool(folders::can_pick(&self.flow.programs)),
            ),
            ("menu", self.console.menu()),
            ("mentions", self.console.mentions()),
            ("console", console),
        ])
    }

    pub(crate) fn made(&self, call: &Call) -> Told {
        let body = &call.body;
        let title = said(body.get("title")).trim().to_string();
        if title.is_empty() {
            return Err(refuse(400, "write what the task is about"));
        }
        let project = said(body.get("project"));
        if !project.is_empty() && self.flow.projects.get(&project).is_none() {
            let why = "that project no longer exists; choose another";
            return Err(refuse(400, why));
        }
        let model = self.chosen_model(&self.settings(), text(body, "model"));
        let mut fields = vec![
            ("title", string(cut(&title, 200))),
            ("description", string(said(body.get("description")))),
            ("project", string(project)),
            ("model", string(model)),
        ];
        fields.extend(effort(body).map(|effort| ("effort", string(effort))));
        let mut card = Card::blank(&self.flow.random.uuid(), fields);
        call.person.takes(&mut card);
        let card = self.flow.store.add(card, true);
        self.flow.runner.acting(card.id(), call.person);
        if holds(body.get("start")) {
            self.flow.start(card.id(), (String::new(), true));
        }
        Ok(card.0)
    }
}
