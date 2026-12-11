use super::args::Format;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::io::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};

const LONGEST_TEXT: usize = 4_000;

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(owned.collect())
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn short(value: &str) -> Value {
    text(&value.chars().take(LONGEST_TEXT).collect::<String>())
}

struct Printed<W> {
    out: W,
    said: String,
    tools: Vec<(String, u64)>,
}

pub struct Printer<W: Write + Send> {
    format: Format,
    printed: Mutex<Printed<W>>,
}

impl<W: Write + Send> Printer<W> {
    pub fn new(out: W, format: Format) -> Self {
        Printer {
            format,
            printed: Mutex::new(Printed {
                out,
                said: String::new(),
                tools: Vec::new(),
            }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Printed<W>> {
        self.printed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn tools(&self) -> Vec<(String, u64)> {
        self.held().tools.clone()
    }

    pub fn finish(&self, answer: &str, result: Value) {
        let mut printed = self.held();
        self.flush(&mut printed);
        let line = match self.format {
            Format::Text => answer.trim_end().to_string(),
            Format::Jsonl => result.to_json(),
        };
        let _ = writeln!(printed.out, "{line}");
        let _ = printed.out.flush();
    }

    fn emit(&self, printed: &mut Printed<W>, event: Value) {
        if self.format == Format::Jsonl {
            let _ = writeln!(printed.out, "{}", event.to_json());
            let _ = printed.out.flush();
        }
    }

    fn flush(&self, printed: &mut Printed<W>) {
        let said = std::mem::take(&mut printed.said);
        if !said.trim().is_empty() {
            let event = object(vec![("type", text("text")), ("text", text(&said))]);
            self.emit(printed, event);
        }
    }

    fn count(printed: &mut Printed<W>, tool: &str) {
        match printed.tools.iter_mut().find(|(name, _)| name == tool) {
            Some((_, count)) => *count += 1,
            None => printed.tools.push((tool.to_string(), 1)),
        }
    }
}

fn event(show: &Show) -> Option<Value> {
    let fields = match show {
        Show::Call { name, args, .. } => vec![
            ("type", text("tool_use")),
            ("name", text(name)),
            ("input", (*args).clone()),
        ],
        Show::Result {
            name,
            ok,
            text: said,
            ..
        } => vec![
            ("type", text("tool_result")),
            ("name", text(name)),
            ("ok", Value::Bool(*ok)),
            ("text", short(said)),
        ],
        Show::Note(said) => vec![("type", text("note")), ("text", short(said))],
        Show::AgentStart {
            id, agent, label, ..
        } => vec![
            ("type", text("agent_start")),
            ("id", text(id)),
            ("agent", text(agent)),
            ("label", text(label)),
        ],
        Show::AgentDone {
            id, ok, text: said, ..
        } => vec![
            ("type", text("agent_done")),
            ("id", text(id)),
            ("ok", Value::Bool(*ok)),
            ("text", short(said)),
        ],
        _ => return None,
    };
    Some(object(fields))
}

impl<W: Write + Send> Front for Printer<W> {
    fn show(&self, show: &Show) {
        let mut printed = self.held();
        match show {
            Show::Text(said) => return printed.said.push_str(said),
            Show::Call { name, .. } => Self::count(&mut printed, name),
            Show::AgentStep { tool, .. } => Self::count(&mut printed, tool),
            _ => {}
        }
        self.flush(&mut printed);
        if let Some(event) = event(show) {
            self.emit(&mut printed, event);
        }
    }

    fn approve(&self, _request: &Request) -> Answer {
        Answer::No
    }

    fn ask(&self, _questions: &[Question]) -> Option<Vec<Vec<String>>> {
        None
    }

    fn cancelled(&self) -> bool {
        false
    }

    fn attended(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{Format, Printer, object, text};
    use sdk::{Front, Show};

    fn lines(printer: &Printer<Vec<u8>>) -> Vec<String> {
        let printed = printer.held();
        let all = String::from_utf8_lossy(&printed.out).into_owned();
        all.lines().map(str::to_string).collect()
    }

    fn played(format: Format) -> Printer<Vec<u8>> {
        let printer = Printer::new(Vec::new(), format);
        let args = object(vec![("path", text("notes.md"))]);
        printer.show(&Show::Text("I will "));
        printer.show(&Show::Text("read it."));
        printer.show(&Show::Usage {
            input: 9,
            output: 3,
        });
        printer.show(&Show::Call {
            name: "read_file",
            args: &args,
            preview: None,
        });
        printer.show(&Show::Result {
            name: "read_file",
            ok: true,
            text: "Notes",
            preview: None,
        });
        printer.show(&Show::AgentStep {
            id: "explore-1",
            label: "Look",
            tool: "grep",
            step: "grep x",
            tokens: 0,
        });
        printer.show(&Show::Text("Done."));
        printer.finish("Done.", object(vec![("type", text("result"))]));
        printer
    }

    #[test]
    fn jsonl_prints_each_event_as_it_happens_and_the_result_last() {
        let printer = played(Format::Jsonl);
        assert_eq!(
            lines(&printer),
            vec![
                r#"{"type":"text","text":"I will read it."}"#,
                r#"{"type":"tool_use","name":"read_file","input":{"path":"notes.md"}}"#,
                r##"{"type":"tool_result","name":"read_file","ok":true,"text":"Notes"}"##,
                r#"{"type":"text","text":"Done."}"#,
                r#"{"type":"result"}"#,
            ]
        );
    }

    #[test]
    fn text_prints_only_the_final_answer() {
        assert_eq!(lines(&played(Format::Text)), vec!["Done."]);
    }

    #[test]
    fn tools_are_counted_for_the_main_agent_and_its_subagents_and_no_one_is_there_to_answer() {
        let printer = played(Format::Text);
        let counted = vec![("read_file".to_string(), 1), ("grep".to_string(), 1)];
        assert_eq!(printer.tools(), counted);
        assert!(!printer.attended() && printer.ask(&[]).is_none());
    }
}
