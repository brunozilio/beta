use super::found::{Found, Kind};
use super::literal::{after, joined};
use super::routes::{Marker, VERBS, marked};

const GO: [Marker; 13] = [
    ("HandleFunc(", "ANY"),
    (".Handle(", "ANY"),
    (".GET(", "GET"),
    (".POST(", "POST"),
    (".PUT(", "PUT"),
    (".DELETE(", "DELETE"),
    (".PATCH(", "PATCH"),
    (".Get(", "GET"),
    (".Post(", "POST"),
    (".Put(", "PUT"),
    (".Delete(", "DELETE"),
    (".Patch(", "PATCH"),
    (".Any(", "ANY"),
];
const ACTIX: [Marker; 5] = [
    ("#[get(", "GET"),
    ("#[post(", "POST"),
    ("#[put(", "PUT"),
    ("#[delete(", "DELETE"),
    ("#[patch(", "PATCH"),
];

pub fn python(text: &str) -> Vec<Found> {
    let prefix = text
        .lines()
        .find_map(|line| {
            (line.contains("APIRouter(") || line.contains("Blueprint("))
                .then(|| after(line, "prefix="))
                .flatten()
        })
        .unwrap_or_default();
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        if !code.starts_with('@') {
            continue;
        }
        let verbs = VERBS
            .iter()
            .chain([("route", "ANY"), ("api_route", "ANY")].iter());
        for (verb, method) in verbs {
            let marker = format!(".{verb}(");
            if let Some(route) = code
                .contains(&marker)
                .then(|| after(code, &marker))
                .flatten()
                .filter(|route| route.starts_with('/') || (route.is_empty() && !prefix.is_empty()))
            {
                found.push(Found::new(
                    Kind::Exposes,
                    method,
                    joined(&prefix, &route),
                    index + 1,
                ));
                break;
            }
        }
    }
    found
}

fn plain(text: &str, markers: &[Marker]) -> Vec<Found> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        let Some((marker, method)) = marked(code, markers) else {
            continue;
        };
        let Some(route) = after(code, marker) else {
            continue;
        };
        let (method, route) = match route.split_once(' ') {
            Some((verb, rest)) if VERBS.iter().any(|(_, upper)| *upper == verb) => (
                VERBS
                    .iter()
                    .find(|(_, upper)| *upper == verb)
                    .map_or(*method, |(_, upper)| *upper),
                rest.to_string(),
            ),
            _ => (*method, route),
        };
        if !route.starts_with('/') {
            continue;
        }
        let method = match *marker == ".route(" {
            true => VERBS
                .iter()
                .find(|(verb, _)| code.contains(&format!("{verb}(")))
                .map_or("ANY", |(_, upper)| *upper),
            false => method,
        };
        found.push(Found::new(
            Kind::Exposes,
            method,
            joined("", &route),
            index + 1,
        ));
    }
    found
}

pub fn ktor(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut prefixes: Vec<(usize, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        let prefix: String = prefixes.iter().map(|(_, part)| part.as_str()).collect();
        if let Some(route) = code
            .starts_with("route(")
            .then(|| after(code, "route("))
            .flatten()
        {
            prefixes.push((depth, joined("", &route)));
        }
        let verb = VERBS
            .iter()
            .find(|(verb, _)| code.starts_with(&format!("{verb}(")));
        if let Some((verb, method)) = verb
            && let Some(route) = after(code, &format!("{verb}("))
        {
            found.push(Found::new(
                Kind::Exposes,
                method,
                joined(&prefix, &route),
                index + 1,
            ));
        }
        let opened = code.matches('{').count();
        let closed = code.matches('}').count();
        depth = (depth + opened).saturating_sub(closed);
        while prefixes.last().is_some_and(|(at, _)| *at >= depth) {
            prefixes.pop();
        }
    }
    found
}

pub fn go(text: &str) -> Vec<Found> {
    plain(text, &GO)
}

pub fn rust(text: &str) -> Vec<Found> {
    let axum: [Marker; 1] = [(".route(", "ANY")];
    let mut found = plain(text, &ACTIX);
    found.extend(plain(text, &axum));
    found
}
