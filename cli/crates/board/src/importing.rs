use crate::assigning::{priority_of, type_of};
use crate::brief;
use crate::card::{Card, mode_for};
use crate::delivery::Delivery;
use crate::flow::Flow;
use crate::owners::Owner;
use crate::people::Person;
use crate::value::string;

impl Delivery {
    pub fn sync(&self, flow: &Flow, person: &Person) -> Result<u64, String> {
        let (jira, own) = flow.issues_of(&Owner::from(person))?;
        let jira = jira.ok_or("no issue tracker connected; add one with /tools")?;
        let jql = self.settings(flow).jql;
        let projects = flow.projects.all();
        let space = |key: &str| {
            let space = key.split('-').next().unwrap_or("");
            let named = projects
                .iter()
                .find(|project| project.text("jira") == space && !space.is_empty());
            named.map_or("", |project| project.text("id"))
        };
        let issues = self.tracker.search(&jira, &jql)?;
        let mut added = 0;
        for issue in issues {
            let project = space(&issue.key);
            let (priority, sort) = (priority_of(&issue.priority), type_of(&issue.kind));
            let cards = flow.store.all();
            let known = cards.iter().find(|card| issue.known(card, (person, own)));
            if let Some(known) = known {
                flow.store.changed((known.id(), false), |card| {
                    issue.refresh(card, project);
                    card.tracked(priority, sort);
                    brief::from_issue(card);
                });
                continue;
            }
            added += 1;
            let mut card = Card::blank(&flow.random.uuid(), issue.fields(project));
            card.set("mode", string(mode_for("backlog")));
            card.tracked(priority, sort);
            brief::from_issue(&mut card);
            if own {
                card.say("account", &person.id);
                person.owns(&mut card);
            }
            flow.store.add(card, false);
        }
        Ok(added)
    }
}
