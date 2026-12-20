use super::front::{Printer, object, text};
use super::inbox::Waited;
use commands::{Filled, Step};
use json::Value;
use sdk::ports::Callback;
use std::io::Write;
use words::tr;

fn pairs(fills: &[(String, String)]) -> Value {
    let each = |(key, value): &(String, String)| Value::Array(vec![text(key), text(value)]);
    Value::Array(fills.iter().map(each).collect())
}

fn step(step: &Step) -> Value {
    let needs = step.needs.as_ref().map_or(Value::Null, |(at, value)| {
        Value::Array(vec![Value::Number(*at as f64), text(value)])
    });
    let choices = step.choices.iter().map(|choice| text(choice));
    object(vec![
        ("header", text(&step.header)),
        ("title", text(&step.title)),
        ("choices", Value::Array(choices.collect())),
        ("fills", pairs(&step.fills)),
        ("secret", Value::Bool(step.secret)),
        ("needs", needs),
        ("optional", Value::Bool(step.optional)),
    ])
}

pub fn answers(value: &Value, steps: usize, back: bool) -> Filled {
    if back && value.as_str() == Some("back") {
        return Filled::Back;
    }
    let Some(given) = value.get("done").and_then(Value::as_array) else {
        return Filled::Left;
    };
    if given.len() != steps {
        return Filled::Left;
    }
    let said = given
        .iter()
        .map(|each| each.as_str().unwrap_or("").to_string());
    Filled::Done(said.collect())
}

impl<W: Write + Send> Printer<W> {
    pub(super) fn typed(&self, kind: &str, title: &str) -> Option<String> {
        let value = self.dialog(kind, vec![("title", text(title))])?;
        value.as_str().map(str::to_string)
    }

    pub(super) fn filled(&self, steps: &[Step], submit: &str, back: bool) -> Filled {
        let fields = vec![
            ("steps", Value::Array(steps.iter().map(step).collect())),
            ("submit", text(submit)),
            ("back", Value::Bool(back)),
        ];
        self.dialog("form", fields)
            .map_or(Filled::Left, |value| answers(&value, steps.len(), back))
    }

    fn pasted(&self, (id, title): (u64, &str), address: &Value, callback: &dyn Callback) -> u64 {
        let address = address.as_str().unwrap_or_default();
        let Err(problem) = callback.pasted(address) else {
            return id;
        };
        let problem = words::translate(&problem);
        let fields = vec![("title", text(title)), ("problem", text(&problem))];
        self.opened("signing", fields)
    }

    pub(super) fn signed(
        &self,
        title: &str,
        callback: &dyn Callback,
        work: &mut (dyn FnMut() + Send),
    ) -> Result<bool, String> {
        let mut id = self.opened("signing", vec![("title", text(title))]);
        callback.cancel(false);
        let cancelled = std::thread::scope(|scope| {
            let job = scope.spawn(work);
            let mut cancelled = false;
            while !job.is_finished() && !cancelled {
                match self.sign_in_said(id) {
                    Waited::Pending => {}
                    Waited::Ended => cancelled = true,
                    Waited::Reply(address) => {
                        id = self.pasted((id, title), &address, callback);
                    }
                }
            }
            if cancelled {
                callback.cancel(true);
            }
            job.join().map(|_| cancelled)
        });
        callback.cancel(false);
        self.closed(id, false);
        let cancelled = cancelled
            .map_err(|_| tr!("the sign-in stopped unexpectedly; try again").to_string())?;
        Ok(!cancelled)
    }

    pub(super) fn edited(&self, path: &str) -> Result<String, String> {
        let content = std::fs::read_to_string(path).unwrap_or_default();
        let fields = vec![("path", text(path)), ("content", text(&content))];
        if let Some(Value::String(new)) = self.dialog("edit", fields) {
            std::fs::write(path, new)
                .map_err(|problem| tr!("cannot write {}: {}", path, problem))?;
        }
        Ok(tr!("the client").to_string())
    }
}

#[cfg(test)]
mod tests;
