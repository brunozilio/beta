use super::front::{object, text};
use super::shown::event;
use super::thought::Thought;
use json::Value;
use sdk::Show;

#[derive(Default)]
pub struct Voice {
    said: String,
    thought: Thought,
}

impl Voice {
    fn mused(&mut self, piece: Option<&str>) -> Option<Value> {
        let (said, last) = match piece {
            Some(piece) => (self.thought.push(piece), false),
            None => (self.thought.close(), true),
        };
        let mut fields = vec![("type", text("thinking")), ("text", text(&said?))];
        fields.extend(last.then_some(("last", Value::Bool(true))));
        Some(object(fields))
    }

    fn spoken(&mut self) -> Option<Value> {
        let said = std::mem::take(&mut self.said);
        let told = || object(vec![("type", text("text")), ("text", text(&said))]);
        (!said.trim().is_empty()).then(told)
    }

    pub fn flush(&mut self) -> Vec<Value> {
        [self.mused(None), self.spoken()]
            .into_iter()
            .flatten()
            .collect()
    }

    pub fn hear(&mut self, show: &Show) -> Vec<Value> {
        match show {
            Show::Thinking(piece) => {
                let told = [self.spoken(), self.mused(Some(piece))];
                told.into_iter().flatten().collect()
            }
            Show::Text(said) => {
                let told = self.mused(None);
                self.said.push_str(said);
                told.into_iter().collect()
            }
            _ => {
                let mut told = self.flush();
                told.extend(event(show));
                told
            }
        }
    }
}
