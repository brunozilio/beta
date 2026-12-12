use super::found::{Found, Kind};

pub struct Repository {
    pub name: String,
    pub stacks: Vec<&'static str>,
}

pub struct Located {
    pub repo: usize,
    pub file: String,
    pub found: Found,
}

impl Located {
    pub fn at(&self) -> String {
        format!("{}:{}", self.file, self.found.line)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub from: usize,
    pub to: usize,
    pub what: String,
    pub read: bool,
    pub from_at: String,
    pub to_at: String,
}

#[derive(Default)]
pub struct Linked {
    pub connections: Vec<Connection>,
    pub unmatched: Vec<String>,
    pub one_sided: Vec<String>,
    pub shared: Vec<String>,
}

const NOISE: [&str; 10] = [
    "service", "svc", "api", "app", "backend", "server", "ms", "internal", "local", "web",
];

pub fn key(name: &str) -> String {
    let name = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    let first = name.split('.').next().unwrap_or(&name);
    let mut words: Vec<&str> = first
        .split(['-', '_'])
        .filter(|word| !word.is_empty())
        .collect();
    while words.len() > 1 && words.last().is_some_and(|word| NOISE.contains(word)) {
        words.pop();
    }
    words.concat()
}

fn segments(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .collect()
}

fn same(a: &[&str], b: &[&str]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x == y || *x == "*" || *y == "*")
}

fn fits(call: &str, route: &str) -> Option<bool> {
    let (call, route) = (segments(call), segments(route));
    if !route.iter().any(|segment| *segment != "*") {
        return None;
    }
    if same(&call, &route) {
        return Some(true);
    }
    let suffix = call.len() > route.len() && same(&call[call.len() - route.len()..], &route);
    let trailing = route.len() == call.len() + 1
        && route.last() == Some(&"*")
        && same(&call, &route[..call.len()]);
    (suffix || trailing).then_some(false)
}

fn methods(call: &str, route: &str) -> Option<bool> {
    let known = call != "ANY" && route != "ANY";
    match known && call != route {
        true => None,
        false => Some(known),
    }
}

fn routes(items: &[Located], linked: &mut Linked) {
    let exposed: Vec<&Located> = items
        .iter()
        .filter(|item| item.found.kind == Kind::Exposes)
        .collect();
    for call in items.iter().filter(|item| item.found.kind == Kind::Calls) {
        let mut best: Vec<(&Located, bool)> = Vec::new();
        for route in exposed.iter().filter(|route| route.repo != call.repo) {
            let Some(exact) = fits(&call.found.name, &route.found.name) else {
                continue;
            };
            let Some(known) = methods(call.found.method, route.found.method) else {
                continue;
            };
            let read = exact && known;
            if best.first().is_some_and(|(_, held)| *held && !read) {
                continue;
            }
            if best.first().is_some_and(|(_, held)| read && !*held) {
                best.clear();
            }
            best.push((route, read));
        }
        let repos: Vec<usize> = best.iter().map(|(route, _)| route.repo).collect();
        let sure = repos.windows(2).all(|pair| pair[0] == pair[1]);
        match best.first() {
            Some((route, read)) => linked.connections.push(Connection {
                from: call.repo,
                to: route.repo,
                what: format!("{} {}", route.found.method, route.found.name),
                read: *read && sure,
                from_at: call.at(),
                to_at: route.at(),
            }),
            None => linked.unmatched.push(format!(
                "{} {} at {}",
                call.found.method,
                call.found.name,
                call.at()
            )),
        }
    }
}

fn channels(items: &[Located], linked: &mut Linked) {
    let consumers: Vec<&Located> = items
        .iter()
        .filter(|item| item.found.kind == Kind::Consumes)
        .collect();
    let publishers: Vec<&Located> = items
        .iter()
        .filter(|item| item.found.kind == Kind::Publishes)
        .collect();
    for publisher in &publishers {
        for consumer in consumers.iter().filter(|consumer| {
            consumer.found.name == publisher.found.name && consumer.repo != publisher.repo
        }) {
            let connection = Connection {
                from: publisher.repo,
                to: consumer.repo,
                what: publisher.found.name.clone(),
                read: true,
                from_at: publisher.at(),
                to_at: consumer.at(),
            };
            if !linked.connections.iter().any(|known| {
                known.from == connection.from
                    && known.to == connection.to
                    && known.what == connection.what
            }) {
                linked.connections.push(connection);
            }
        }
    }
    let alone = |item: &&Located, others: &[&Located]| {
        !others
            .iter()
            .any(|other| other.found.name == item.found.name)
    };
    for (side, mine, others) in [
        ("published, consumed by none", &publishers, &consumers),
        ("consumed, published by none", &consumers, &publishers),
    ] {
        for item in mine.iter().filter(|item| alone(item, others)) {
            linked
                .one_sided
                .push(format!("{} {side} at {}", item.found.name, item.at()));
        }
    }
}

fn addresses(items: &[Located], repositories: &[Repository], linked: &mut Linked) {
    let keys: Vec<String> = repositories
        .iter()
        .map(|repository| key(&repository.name))
        .collect();
    for item in items.iter().filter(|item| item.found.kind == Kind::Address) {
        let wanted = key(&item.found.name);
        let Some(to) = keys
            .iter()
            .position(|known| !known.is_empty() && *known == wanted)
        else {
            continue;
        };
        let known = linked
            .connections
            .iter()
            .any(|connection| connection.from == item.repo && connection.to == to);
        if to != item.repo && !known {
            linked.connections.push(Connection {
                from: item.repo,
                to,
                what: format!("address {}", item.found.name),
                read: false,
                from_at: item.at(),
                to_at: String::new(),
            });
        }
    }
}

fn contracts(items: &[Located], repositories: &[Repository], linked: &mut Linked) {
    let declared: Vec<&Located> = items
        .iter()
        .filter(|item| item.found.kind == Kind::Contract)
        .collect();
    let mut seen: Vec<&str> = Vec::new();
    for item in &declared {
        let name = item.found.name.as_str();
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let mut repos: Vec<usize> = declared
            .iter()
            .filter(|other| other.found.name == name)
            .map(|other| other.repo)
            .collect();
        repos.sort_unstable();
        repos.dedup();
        if repos.len() > 1 {
            let names: Vec<&str> = repos
                .iter()
                .map(|repo| repositories[*repo].name.as_str())
                .collect();
            linked
                .shared
                .push(format!("{name} declared in {}", names.join(", ")));
        }
    }
}

pub fn link(items: &[Located], repositories: &[Repository]) -> Linked {
    let mut linked = Linked::default();
    routes(items, &mut linked);
    channels(items, &mut linked);
    addresses(items, repositories, &mut linked);
    contracts(items, repositories, &mut linked);
    linked
}
