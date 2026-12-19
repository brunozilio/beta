use json::Value;
use sdk::hook::{Core, Event, HookResult, Llm};
use sdk::{Message, ToolCtx};
use std::sync::Mutex;

pub type Asked = (String, Option<String>, Option<String>, Vec<Message>);

pub struct Answering {
    pub messages: Vec<Message>,
    pub answer: String,
    pub asked: Mutex<Vec<Asked>>,
}

impl Answering {
    pub fn new(messages: Vec<Message>, answer: &str) -> Self {
        Answering {
            messages,
            answer: answer.to_string(),
            asked: Mutex::new(Vec::new()),
        }
    }

    pub fn lent<'a>(&'a self, ctx: ToolCtx<'a>) -> ToolCtx<'a> {
        ToolCtx {
            core: Some(self),
            ..ctx
        }
    }
}

impl Core for Answering {
    fn messages(&self) -> Vec<Message> {
        self.messages.clone()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, request: Llm) -> Result<String, String> {
        let seen = (
            request.label.to_string(),
            request.model.map(str::to_string),
            request.system.map(str::to_string),
            request.messages,
        );
        self.asked.lock().unwrap().push(seen);
        Ok(self.answer.clone())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("no tool in this test".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}
