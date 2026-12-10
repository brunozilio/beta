use super::position::{Point, column, line_of};
use super::uri::{inside, shown, to_path};
use json::Value;
use sdk::ports::Files;
use std::collections::BTreeMap;

const SOURCE_WIDTH: usize = 160;
const HOVER_WIDTH: usize = 2000;
const KINDS: [&str; 26] = [
    "file",
    "module",
    "namespace",
    "package",
    "class",
    "method",
    "property",
    "field",
    "constructor",
    "enum",
    "interface",
    "function",
    "variable",
    "constant",
    "string",
    "number",
    "boolean",
    "array",
    "object",
    "key",
    "null",
    "enum member",
    "struct",
    "event",
    "operator",
    "type parameter",
];
const SEVERITIES: [&str; 4] = ["error", "warning", "info", "hint"];

pub struct Sources<'a> {
    files: &'a dyn Files,
    root: &'a str,
    read: BTreeMap<String, Option<String>>,
}

impl<'a> Sources<'a> {
    pub fn new(files: &'a dyn Files, root: &'a str) -> Self {
        Sources {
            files,
            root,
            read: BTreeMap::new(),
        }
    }

    fn line(&mut self, uri: &str, line: usize) -> Option<String> {
        let path = to_path(uri)?;
        inside(self.root, &path)?;
        let files = self.files;
        let text = self
            .read
            .entry(path)
            .or_insert_with_key(|path| files.read(path).ok());
        line_of(text.as_ref()?, line).map(str::to_string)
    }

    fn place(&mut self, uri: &str, start: Point) -> (String, Option<String>) {
        let source = self.line(uri, start.line);
        let col = match &source {
            Some(line) => column(line, start.units),
            None => start.units + 1,
        };
        let at = format!("{}:{}:{col}", shown(self.root, uri), start.line + 1);
        (at, source)
    }

    fn located(&mut self, uri: &str, start: Point) -> String {
        let (at, source) = self.place(uri, start);
        match source.map(|line| clip(line.trim(), SOURCE_WIDTH)) {
            Some(line) if !line.is_empty() => format!("{at}  {line}"),
            _ => at,
        }
    }
}

fn clip(text: &str, width: usize) -> String {
    match text.char_indices().nth(width) {
        Some((cut, _)) => format!("{}…", text.get(..cut).unwrap_or(text)),
        None => text.to_string(),
    }
}

fn start(range: Option<&Value>) -> Option<Point> {
    Point::of(range?.get("start")?)
}

fn target(item: &Value) -> Option<(&str, Point)> {
    let field = |key: &str| item.get(key);
    let uri = field("uri").or(field("targetUri"))?.as_str()?;
    let range = field("range").or(field("targetSelectionRange"));
    Some((uri, start(range)?))
}

pub fn listed(result: &Value) -> Vec<Value> {
    match result {
        Value::Array(items) => items.clone(),
        Value::Null => Vec::new(),
        single => vec![single.clone()],
    }
}

fn capped(mut lines: Vec<String>, cap: usize, hint: &str) -> String {
    if lines.is_empty() {
        return "nothing found".to_string();
    }
    let more = lines.len().saturating_sub(cap);
    lines.truncate(cap);
    if more > 0 {
        lines.push(format!("... {more} more; {hint}"));
    }
    lines.join("\n")
}

pub fn locations(sources: &mut Sources, items: &[Value], cap: usize) -> String {
    let lines = items
        .iter()
        .filter_map(target)
        .map(|(uri, point)| sources.located(uri, point))
        .collect();
    capped(
        lines,
        cap,
        "narrow it with a path or a more specific symbol",
    )
}

fn kind(item: &Value) -> &'static str {
    let number = item.get("kind").and_then(Value::as_f64).unwrap_or(0.0) as usize;
    KINDS
        .get(number.wrapping_sub(1))
        .copied()
        .unwrap_or("symbol")
}

fn nested(item: &Value, depth: usize, out: &mut Vec<String>) {
    let name = item.get("name").and_then(Value::as_str).unwrap_or("?");
    let range = item.get("selectionRange").or(item.get("range"));
    let line = start(range).map_or(0, |point| point.line + 1);
    out.push(format!(
        "{}{line} {} {name}",
        "  ".repeat(depth),
        kind(item)
    ));
    for child in item
        .get("children")
        .and_then(Value::as_array)
        .unwrap_or_default()
    {
        nested(child, depth + 1, out);
    }
}

pub fn symbols(sources: &mut Sources, items: &[Value], cap: usize) -> String {
    let mut lines = Vec::new();
    for item in items {
        match item.get("location").and_then(target) {
            Some((uri, point)) => {
                let (at, _) = sources.place(uri, point);
                let name = item.get("name").and_then(Value::as_str).unwrap_or("?");
                lines.push(format!("{at} {} {name}", kind(item)));
            }
            None => nested(item, 0, &mut lines),
        }
    }
    capped(lines, cap, "ask about one symbol by name")
}

fn plain(contents: &Value) -> String {
    match contents {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().map(plain).collect::<Vec<_>>().join("\n"),
        other => other
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    }
}

pub fn hover(result: &Value) -> String {
    let text = result.get("contents").map(plain).unwrap_or_default();
    match text.trim() {
        "" => "nothing found".to_string(),
        text => clip(text, HOVER_WIDTH),
    }
}

fn severity(item: &Value) -> usize {
    item.get("severity").and_then(Value::as_f64).unwrap_or(1.0) as usize
}

pub fn problems(
    sources: &mut Sources,
    uri: &str,
    items: &[Value],
    worst: usize,
    cap: usize,
) -> Option<String> {
    let kept = items.iter().filter(|item| severity(item) <= worst);
    let lines: Vec<String> = kept
        .map(|item| {
            let point = start(item.get("range")).unwrap_or(Point { line: 0, units: 0 });
            let (at, _) = sources.place(uri, point);
            let label = SEVERITIES
                .get(severity(item).wrapping_sub(1))
                .unwrap_or(&"error");
            let message = item.get("message").and_then(Value::as_str).unwrap_or("");
            let message = message.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("{at} {label}: {}", clip(&message, SOURCE_WIDTH))
        })
        .collect();
    (!lines.is_empty()).then(|| capped(lines, cap, "fix these first"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use json::parse;
    use testkit::Memory;

    fn disk() -> Memory {
        let disk = Memory::default();
        sdk::ports::Files::write(
            &disk,
            "/work/src/A.java",
            "class A {\n    void 🙂run() { go(); }\n}\n",
        )
        .unwrap();
        disk
    }

    #[test]
    fn locations_show_the_place_and_the_trimmed_line_relative_to_the_workspace() {
        let disk = disk();
        let mut sources = Sources::new(&disk, "/work");
        let items = listed(&parse(r#"[
            {"uri":"file:///work/src/A.java","range":{"start":{"line":1,"character":16},"end":{}}},
            {"targetUri":"file:///lib/B.java","targetSelectionRange":{"start":{"line":0,"character":4}}},
            {"uri":"file:///work/src/A.java","range":{"start":{"line":0,"character":6}}}
        ]"#).unwrap());
        assert_eq!(
            locations(&mut sources, &items, 2),
            "src/A.java:2:16  void 🙂run() { go(); }\n/lib/B.java:1:5\n... 1 more; narrow it with a path or a more specific symbol"
        );
        assert_eq!(locations(&mut sources, &[], 5), "nothing found");
    }

    #[test]
    fn document_symbols_are_nested_and_workspace_symbols_carry_their_place() {
        let disk = disk();
        let mut sources = Sources::new(&disk, "/work");
        let tree = listed(&parse(r#"[{"name":"A","kind":5,"selectionRange":{"start":{"line":0,"character":6}},
            "children":[{"name":"run()","kind":6,"selectionRange":{"start":{"line":1,"character":9}}}]}]"#).unwrap());
        assert_eq!(
            symbols(&mut sources, &tree, 10),
            "1 class A\n  2 method run()"
        );
        let flat = listed(&parse(r#"[{"name":"A","kind":5,"location":{"uri":"file:///work/src/A.java","range":{"start":{"line":0,"character":6}}}}]"#).unwrap());
        assert_eq!(symbols(&mut sources, &flat, 10), "src/A.java:1:7 class A");
    }

    #[test]
    fn hover_text_is_taken_from_any_shape_the_server_uses() {
        assert_eq!(
            hover(&parse(r#"{"contents":{"kind":"markdown","value":" void run() "}}"#).unwrap()),
            "void run()"
        );
        assert_eq!(
            hover(&parse(r#"{"contents":["a",{"language":"java","value":"b"}]}"#).unwrap()),
            "a\nb"
        );
        assert_eq!(hover(&Value::Null), "nothing found");
    }

    #[test]
    fn problems_keep_the_wanted_severities_on_one_line_each() {
        let disk = disk();
        let mut sources = Sources::new(&disk, "/work");
        let items = listed(&parse(r#"[
            {"range":{"start":{"line":1,"character":20}},"severity":1,"message":"go cannot\n  be resolved"},
            {"range":{"start":{"line":0,"character":0}},"severity":2,"message":"unused"}
        ]"#).unwrap());
        let uri = "file:///work/src/A.java";
        assert_eq!(
            problems(&mut sources, uri, &items, 1, 5).as_deref(),
            Some("src/A.java:2:20 error: go cannot be resolved")
        );
        assert_eq!(
            problems(&mut sources, uri, &items, 2, 5)
                .unwrap()
                .lines()
                .count(),
            2
        );
        assert_eq!(problems(&mut sources, uri, &[], 1, 5), None);
    }
}
