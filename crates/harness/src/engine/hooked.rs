use super::{Engine, Inner, Part, user};
use crate::hooks::{self, Event, Place, Said, When};
use json::Value;
use sdk::{Block, Show};

impl Engine<'_> {
    pub fn hooks(&self, when: When, tool: Option<&str>, fields: Vec<(&str, Value)>) -> Said {
        let host = self.host;
        let place = Place {
            files: host.files,
            shell: host.shell,
            home: &host.home,
            root: &host.root,
        };
        let event = Event { when, tool, fields };
        hooks::run(self.hooks, event, &place, &|name, text| {
            self.hook_agent(name, text)
        })
    }

    fn hook_agent(&self, name: &str, text: &str) -> Said {
        let front = self.host.front;
        let Some(agent) = self.parts.agents.iter().find(|agent| agent.name() == name) else {
            return Said::Blocked(format!(
                "a hook names the agent `{name}`, which does not exist; fix the hooks in the configuration"
            ));
        };
        let quiet = Inner::new(front, name);
        let mut messages = vec![user(vec![Block::Text(text.to_string())])];
        let who = format!("hook {name}");
        let done = self.invoked(&who, (name, text), || {
            self.work(agent.as_ref(), &quiet, &mut messages, Part::Helper, &who)
        });
        match done {
            Err(refusal) => {
                front.show(&Show::Note(&format!(
                    "The hook agent {name} failed: {refusal}"
                )));
                Said::Quiet
            }
            Ok(outcome) => hooks::answer(&outcome.text),
        }
    }
}
