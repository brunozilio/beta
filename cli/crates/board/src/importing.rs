use crate::assigning::{matched, priority_of};
use crate::brief;
use crate::card::{Card, mode_for};
use crate::delivery::Delivery;
use crate::flow::Flow;
use crate::jira::Issue;
use crate::owners::Owner;
use crate::people::Person;
use crate::roster::Known;
use crate::settings::Jira;
use crate::value::string;

impl Delivery {
    fn mine(&self, jira: &Jira, issues: &[Issue], person: &Person) -> Option<(String, Known)> {
        if !issues
            .iter()
            .any(|issue| !issue.assignee.account.is_empty())
        {
            return None;
        }
        let account = self.tracker.account(jira).ok()?;
        (!account.is_empty()).then(|| (account, Known::of(person)))
    }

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
        let mine = own.then(|| self.mine(&jira, &issues, person)).flatten();
        let people = flow.people();
        let mut added = 0;
        for issue in issues {
            let project = space(&issue.key);
            let assignee = matched(&issue.assignee, &people, mine.as_ref());
            let priority = priority_of(&issue.priority);
            let cards = flow.store.all();
            let known = cards.iter().find(|card| issue.known(card, (person, own)));
            if let Some(known) = known {
                flow.store.changed((known.id(), false), |card| {
                    issue.refresh(card, project);
                    card.tracked(assignee, priority);
                    brief::from_issue(card);
                });
                continue;
            }
            added += 1;
            let mut card = Card::blank(&flow.random.uuid(), issue.fields(project));
            card.set("mode", string(mode_for("backlog")));
            card.tracked(assignee, priority);
            brief::from_issue(&mut card);
            if own {
                card.say("account", &person.id);
                person.takes(&mut card);
            }
            flow.store.add(card, false);
        }
        Ok(added)
    }
}
