use super::{Moment, fire};
use json::Value;
use sdk::hook::{Core, Event, HookResult, Llm};
use sdk::{Hit, Message};

pub(super) struct Handle<'h> {
    moment: &'h Moment<'h>,
    started: Vec<(String, String)>,
}

impl<'h> Handle<'h> {
    pub(super) fn new(moment: &'h Moment<'h>, hook: &str, event: &str) -> Self {
        let mut started = moment.started.to_vec();
        started.push((hook.to_string(), event.to_string()));
        Handle { moment, started }
    }
}

impl Core for Handle<'_> {
    fn messages(&self) -> Vec<Message> {
        self.moment.reach.messages()
    }

    fn skills(&self) -> Vec<String> {
        self.moment.reach.skills()
    }

    fn llm(&self, request: Llm) -> Result<String, String> {
        self.moment.reach.llm(&self.started, request)
    }

    fn tool(&self, name: &str, args: &Value) -> Result<String, String> {
        self.moment.reach.tool(&self.started, name, args)
    }

    fn agent(&self, name: &str, prompt: &str) -> Result<String, String> {
        self.moment.reach.agent(&self.started, name, prompt)
    }

    fn searches(&self) -> bool {
        self.moment.reach.searches()
    }

    fn search(&self, query: &str) -> Result<Vec<Hit>, String> {
        self.moment.reach.search(query)
    }

    fn threads(&self) -> Vec<sdk::hook::Thread> {
        self.moment.reach.threads()
    }

    fn tell(&self, thread: &str, message: &str) -> Result<String, String> {
        self.moment.reach.tell(&self.started, thread, message)
    }

    fn set_task(&self, task: Option<&str>) {
        *runtime::held(self.moment.task) = task.map(str::to_string);
    }

    fn fire(&self, event: &Event) -> HookResult {
        let moment = Moment {
            started: &self.started,
            ..*self.moment
        };
        fire(&moment, event)
    }
}
