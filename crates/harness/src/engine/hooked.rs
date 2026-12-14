use super::{Engine, Inner, Part, Place, user};
use crate::dispatch::Started;
use sdk::{Block, Show};

impl Engine<'_> {
    pub(crate) fn hook_agent(
        &self,
        started: &Started,
        name: &str,
        text: &str,
    ) -> Result<String, String> {
        let front = self.host.front;
        let Some(agent) = self.parts.agents.iter().find(|agent| agent.name() == name) else {
            return Err(format!(
                "a hook names the agent `{name}`, which the session does not have; name one of its agents in the hook"
            ));
        };
        let quiet = Inner::new(front, name);
        let mut messages = vec![user(vec![Block::Text(text.to_string())])];
        let who = format!("hook {name}");
        let place = Place {
            started_by: started.to_vec(),
            ..Place::default()
        };
        let done = self.invoked(&who, (name, text), || {
            let part = (Part::Helper, who.as_str());
            self.work_in(agent.as_ref(), &quiet, &mut messages, part, &place)
        });
        match done {
            Ok(outcome) => Ok(outcome.text),
            Err(refusal) => {
                front.show(&Show::Note(&format!(
                    "The hook agent {name} failed: {refusal}"
                )));
                Ok(String::new())
            }
        }
    }
}
