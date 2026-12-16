use super::dialog::{index, texts};
use super::front::{Printer, object, text};
use commands::{Aside, Console, Entry, Filled, Meter, Picture, Seen, Step, Tab, Tone, Zone};
use json::Value;
use sdk::ports::Callback;
use std::io::Write;
use ui::theme::{Level, Theme};

fn entries(entries: &[Entry]) -> Value {
    let each = |entry: &Entry| {
        object(vec![
            ("name", text(&entry.name)),
            ("description", text(&entry.description)),
        ])
    };
    Value::Array(entries.iter().map(each).collect())
}

fn number(value: usize) -> Value {
    Value::Number(value as f64)
}

impl<W: Write + Send> Printer<W> {
    pub(super) fn event(&self, kind: &str, fields: Vec<(&str, Value)>) -> Result<(), String> {
        let mut shown = vec![("type", text(kind))];
        shown.extend(fields);
        self.tell(object(shown));
        Ok(())
    }

    pub(super) fn busy(&self, on: bool, about: Vec<(&str, Value)>) {
        let mut fields = vec![("on", Value::Bool(on))];
        fields.extend(about);
        let _ = self.event("busy", fields);
    }

    fn busy_while(&self, about: Vec<(&str, Value)>, work: &mut dyn FnMut()) -> Result<(), String> {
        self.busy(true, about);
        work();
        self.busy(false, Vec::new());
        Ok(())
    }
}

impl<W: Write + Send> Console for Printer<W> {
    fn signing(
        &self,
        title: &str,
        callback: &dyn Callback,
        work: &mut (dyn FnMut() + Send),
    ) -> Result<bool, String> {
        self.signed(title, callback, work)
    }

    fn notice(&self, said: &str) -> Result<(), String> {
        self.event("notice", vec![("text", text(said))])
    }

    fn brief(&self, said: &str) -> Result<(), String> {
        self.event("brief", vec![("text", text(said))])
    }

    fn withdraw(&self) -> Result<(), String> {
        self.event("withdraw", Vec::new())
    }

    fn print(&self, said: &str) -> Result<(), String> {
        self.event("print", vec![("text", text(said))])
    }

    fn clear(&self) -> Result<(), String> {
        self.event("clear", Vec::new())
    }

    fn replay(
        &self,
        _messages: &[sdk::Message],
        _tallies: &[(usize, String)],
    ) -> Result<(), String> {
        Ok(())
    }

    fn tone(&self, _tone: Tone, said: &str) -> String {
        said.to_string()
    }

    fn choose(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let fields = vec![
            ("title", text(title)),
            ("body", texts(body)),
            ("choices", texts(choices)),
        ];
        Ok(self.picked("choose", fields, choices.len()))
    }

    fn pick(&self, title: &str, choices: &[&str]) -> Result<Option<usize>, String> {
        let fields = vec![("title", text(title)), ("choices", texts(choices))];
        Ok(self.picked("pick", fields, choices.len()))
    }

    fn turn(
        &self,
        title: &str,
        choices: &[&str],
        turns: &[bool],
    ) -> Result<Option<(usize, isize)>, String> {
        let turning = turns.iter().map(|each| Value::Bool(*each));
        let fields = vec![
            ("title", text(title)),
            ("choices", texts(choices)),
            ("turns", Value::Array(turning.collect())),
        ];
        let value = self.dialog("turn", fields);
        Ok(value.and_then(|value| turned(&value, choices.len(), turns)))
    }

    fn watch(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let fields = vec![
            ("title", text(title)),
            ("body", texts(body)),
            ("choices", texts(choices)),
        ];
        Ok(self.watched(("watch", fields), choices.len(), changed))
    }

    fn offer(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let fields = vec![
            ("title", text(title)),
            ("body", texts(body)),
            ("choices", texts(choices)),
        ];
        Ok(self.watched(("offer", fields), choices.len(), changed))
    }

    fn text(&self, title: &str) -> Result<Option<String>, String> {
        Ok(self.typed("text", title))
    }

    fn secret(&self, title: &str) -> Result<Option<String>, String> {
        Ok(self.typed("secret", title))
    }

    fn form(&self, steps: &[Step], submit: &str, back: bool) -> Result<Filled, String> {
        Ok(self.filled(steps, submit, back))
    }

    fn loading(&self, title: &str, said: &str, work: &mut dyn FnMut()) -> Result<(), String> {
        self.busy_while(vec![("title", text(title)), ("text", text(said))], work)
    }

    fn tabs(&self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String> {
        if tabs.is_empty() {
            return Ok(false);
        }
        let shown = tabs.iter().map(|(title, lines)| {
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            object(vec![("title", text(title)), ("lines", texts(&lines))])
        });
        let fields = vec![
            ("tabs", Value::Array(shown.collect())),
            ("opened", number(opened)),
        ];
        self.dialog("tabs", fields);
        Ok(true)
    }

    fn slide(
        &self,
        title: &str,
        levels: &[&str],
        selected: usize,
    ) -> Result<Option<usize>, String> {
        let fields = vec![
            ("title", text(title)),
            ("levels", texts(levels)),
            ("selected", number(selected)),
        ];
        Ok(self.picked("slide", fields, levels.len()))
    }

    fn fields(
        &self,
        title: &str,
        fields: &[(&str, String)],
        choices: &[&str],
    ) -> Result<Option<usize>, String> {
        let pairs = fields
            .iter()
            .map(|(label, value)| Value::Array(vec![text(label), text(value)]));
        let shown = vec![
            ("title", text(title)),
            ("fields", Value::Array(pairs.collect())),
            ("choices", texts(choices)),
        ];
        Ok(self.picked("fields", shown, choices.len()))
    }

    fn gauge(&self, meter: &Meter) -> Vec<String> {
        crate::screen::gauged(&Theme::new(Level::Plain), meter)
    }

    fn zone(&self) -> Zone {
        crate::screen::zone::local()
    }

    fn pictures(&self) -> Vec<Picture> {
        Vec::new()
    }

    fn menu(&self, menu: Vec<Entry>, arguments: Vec<(String, Vec<Entry>)>) {
        let arguments = arguments
            .iter()
            .map(|(name, each)| (name.clone(), entries(each)));
        let _ = self.event(
            "menu",
            vec![
                ("entries", entries(&menu)),
                ("arguments", Value::Object(arguments.collect())),
            ],
        );
    }

    fn mentions(&self, agents: Vec<Entry>, skills: Vec<Entry>) {
        let _ = self.event(
            "mentions",
            vec![("agents", entries(&agents)), ("skills", entries(&skills))],
        );
    }

    fn working(&self, work: &mut dyn FnMut()) -> Result<(), String> {
        self.busy_while(Vec::new(), work)
    }

    fn working_beside(&self, work: &mut dyn FnMut(), _aside: &Aside) -> Result<(), String> {
        self.busy_while(Vec::new(), work)
    }

    fn suggest(&self, next: &str) -> Result<(), String> {
        self.event("suggest", vec![("text", text(next))])
    }

    fn moved(&self, mode: usize) -> Result<(), String> {
        let listed = builtin::modes::listed();
        let name = listed.get(mode).map_or("", |(name, _)| *name);
        self.event("moved", vec![("mode", text(name))])
    }

    fn code(
        &self,
        code: &str,
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String> {
        let fields = vec![("code", text(code)), ("choices", texts(choices))];
        Ok(self.watched(("code", fields), choices.len(), changed))
    }

    fn edit(&self, path: &str) -> Result<String, String> {
        self.edited(path)
    }

    fn reveal(&self, folder: &str) -> Result<(), String> {
        self.event("reveal", vec![("folder", text(folder))])
    }
}

fn turned(value: &Value, count: usize, turns: &[bool]) -> Option<(usize, isize)> {
    if let Some(at) = index(value, count) {
        return Some((at, 0));
    }
    let at = index(value.get("index")?, count)?;
    let delta = value.get("delta").and_then(Value::as_f64).unwrap_or(0.0);
    if delta.abs() < 0.5 {
        return Some((at, 0));
    }
    if !turns.get(at).copied().unwrap_or(false) {
        return None;
    }
    Some((at, if delta < 0.0 { -1 } else { 1 }))
}

#[cfg(test)]
mod tests;
