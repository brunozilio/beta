use super::found::{Found, Kind, Stack};
use super::handlers;
use super::literal::{after, joined};

pub(super) type Marker = (&'static str, &'static str);

const SPRING: [Marker; 7] = [
    ("@GetMapping", "GET"),
    ("@PostMapping", "POST"),
    ("@PutMapping", "PUT"),
    ("@DeleteMapping", "DELETE"),
    ("@PatchMapping", "PATCH"),
    ("@RequestMapping", "ANY"),
    ("@Path(", "ANY"),
];
const ASPNET: [Marker; 10] = [
    ("[HttpGet", "GET"),
    ("[HttpPost", "POST"),
    ("[HttpPut", "PUT"),
    ("[HttpDelete", "DELETE"),
    ("[HttpPatch", "PATCH"),
    (".MapGet(", "GET"),
    (".MapPost(", "POST"),
    (".MapPut(", "PUT"),
    (".MapDelete(", "DELETE"),
    (".MapPatch(", "PATCH"),
];
const REFIT: [Marker; 5] = [
    ("[Get(", "GET"),
    ("[Post(", "POST"),
    ("[Put(", "PUT"),
    ("[Delete(", "DELETE"),
    ("[Patch(", "PATCH"),
];
const NEST: [Marker; 6] = [
    ("@Get(", "GET"),
    ("@Post(", "POST"),
    ("@Put(", "PUT"),
    ("@Delete(", "DELETE"),
    ("@Patch(", "PATCH"),
    ("@All(", "ANY"),
];
pub(super) const VERBS: [Marker; 5] = [
    ("get", "GET"),
    ("post", "POST"),
    ("put", "PUT"),
    ("delete", "DELETE"),
    ("patch", "PATCH"),
];
const RECEIVERS: [&str; 6] = ["app", "router", "server", "api", "routes", "route"];

fn class_line(code: &str) -> Option<&str> {
    let words: Vec<&str> = code.split_whitespace().collect();
    let at = words
        .iter()
        .position(|word| *word == "class" || *word == "interface")?;
    words
        .get(at + 1)
        .map(|name| name.split(['<', ':', '(', '{']).next().unwrap_or(name))
}

pub(super) fn marked<'a>(code: &str, markers: &'a [Marker]) -> Option<&'a Marker> {
    markers.iter().find(|(marker, _)| code.contains(marker))
}

fn spring_method(code: &str, method: &'static str) -> &'static str {
    let named = VERBS
        .iter()
        .find(|(verb, _)| code.contains(&format!("RequestMethod.{}", verb.to_ascii_uppercase())));
    named.map_or(method, |(_, found)| found)
}

struct Classed {
    prefix: String,
    raw: Option<String>,
    seen: bool,
    pending: Option<(String, usize)>,
}

fn classed(text: &str, stack: Stack) -> Vec<Found> {
    let calls = text.contains("@FeignClient");
    let kind = if calls { Kind::Calls } else { Kind::Exposes };
    let mut state = Classed {
        prefix: String::new(),
        raw: None,
        seen: false,
        pending: None,
    };
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        let line_no = index + 1;
        if let Some(name) = class_line(code).filter(|_| !state.seen) {
            state.seen = true;
            let controller = name
                .strip_suffix("Controller")
                .unwrap_or(name)
                .to_ascii_lowercase();
            state.prefix = state
                .raw
                .take()
                .unwrap_or_default()
                .replace("[controller]", &controller);
            continue;
        }
        match stack {
            Stack::Java | Stack::Kotlin => spring(code, line_no, kind, &mut state, &mut found),
            Stack::Dotnet => aspnet(code, line_no, &mut state, &mut found),
            _ => nest(code, line_no, &mut state, &mut found),
        }
    }
    found
}

fn spring(code: &str, line: usize, kind: Kind, state: &mut Classed, found: &mut Vec<Found>) {
    let Some((marker, method)) = marked(code, &SPRING) else {
        return;
    };
    let route = after(code, marker).unwrap_or_default();
    if !state.seen {
        state.raw = Some(route);
        return;
    }
    found.push(Found::new(
        kind,
        spring_method(code, method),
        joined(&state.prefix, &route),
        line,
    ));
}

fn aspnet(code: &str, line: usize, state: &mut Classed, found: &mut Vec<Found>) {
    if let Some((marker, method)) = marked(code, &REFIT) {
        found.push(Found::new(
            Kind::Calls,
            method,
            joined("", &after(code, marker).unwrap_or_default()),
            line,
        ));
        return;
    }
    let attribute = code.starts_with('[');
    if code.starts_with("[Route(") {
        let route = after(code, "[Route(").unwrap_or_default();
        match state.seen {
            false => state.raw = Some(route),
            true => state.pending = Some((route, line)),
        }
        return;
    }
    if let Some((marker, method)) = marked(code, &ASPNET) {
        let given = after(code, marker);
        let minimal = marker.starts_with('.');
        let route = given
            .or_else(|| state.pending.take().map(|(route, _)| route))
            .unwrap_or_default();
        let prefix = if minimal { "" } else { state.prefix.as_str() };
        found.push(Found::new(
            Kind::Exposes,
            method,
            joined(prefix, &route),
            line,
        ));
        return;
    }
    if let Some((route, at)) = state.pending.take_if(|_| !attribute) {
        found.push(Found::new(
            Kind::Exposes,
            "ANY",
            joined(&state.prefix, &route),
            at,
        ));
    }
}

fn nest(code: &str, line: usize, state: &mut Classed, found: &mut Vec<Found>) {
    if code.contains("@Controller(") && !state.seen {
        state.raw = Some(after(code, "@Controller(").unwrap_or_default());
        return;
    }
    if let Some((marker, method)) = marked(code, &NEST).filter(|_| state.seen) {
        let route = after(code, marker).unwrap_or_default();
        found.push(Found::new(
            Kind::Exposes,
            method,
            joined(&state.prefix, &route),
            line,
        ));
        return;
    }
    for receiver in RECEIVERS {
        for (verb, method) in VERBS {
            let marker = format!("{receiver}.{verb}(");
            if let Some(route) = code
                .contains(&marker)
                .then(|| after(code, &marker))
                .flatten()
                .filter(|route| route.starts_with('/'))
            {
                found.push(Found::new(Kind::Exposes, method, joined("", &route), line));
                return;
            }
        }
    }
}

pub fn scan(path: &str, text: &str) -> Vec<Found> {
    match Stack::of(path) {
        Some(stack @ (Stack::Java | Stack::Dotnet | Stack::Script)) => classed(text, stack),
        Some(Stack::Kotlin) => {
            let mut found = classed(text, Stack::Kotlin);
            found.extend(handlers::ktor(text));
            found
        }
        Some(Stack::Python) => handlers::python(text),
        Some(Stack::Go) => handlers::go(text),
        Some(Stack::Rust) => handlers::rust(text),
        None => Vec::new(),
    }
}
