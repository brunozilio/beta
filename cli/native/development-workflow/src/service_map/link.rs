use super::found::{Found, Kind};

pub struct Repository {
    pub name: String,
    pub stacks: Vec<&'static str>,
    pub setup: super::setup::Setup,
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
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loose {
    pub repo: usize,
    pub what: String,
    pub at: String,
    pub more: usize,
    pub call: bool,
}

#[derive(Default)]
pub struct Linked {
    pub connections: Vec<Connection>,
    pub loose: Vec<Loose>,
    pub shared: Vec<String>,
}

impl Linked {
    pub fn add(&mut self, connection: Connection) {
        let known = self.connections.iter_mut().find(|known| {
            known.from == connection.from
                && known.to == connection.to
                && known.what == connection.what
        });
        match known {
            Some(known) => known.more += 1,
            None => self.connections.push(connection),
        }
    }

    pub fn loose(&mut self, repo: usize, what: String, at: String, call: bool) {
        let known = self
            .loose
            .iter_mut()
            .find(|known| known.repo == repo && known.what == what);
        match known {
            Some(known) => known.more += 1,
            None => self.loose.push(Loose {
                repo,
                what,
                at,
                more: 0,
                call,
            }),
        }
    }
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

fn channels(items: &[Located], linked: &mut Linked) {
    let of = |kind: Kind| -> Vec<&Located> {
        items
            .iter()
            .filter(|item| item.found.kind == kind)
            .collect()
    };
    let (consumers, publishers) = (of(Kind::Consumes), of(Kind::Publishes));
    for publisher in &publishers {
        let reached = consumers.iter().filter(|consumer| {
            consumer.found.name == publisher.found.name && consumer.repo != publisher.repo
        });
        for consumer in reached {
            linked.add(Connection {
                from: publisher.repo,
                to: consumer.repo,
                what: publisher.found.name.clone(),
                read: true,
                from_at: publisher.at(),
                to_at: consumer.at(),
                more: 0,
            });
        }
    }
    let alone = |item: &&&Located, others: &[&Located]| {
        !others
            .iter()
            .any(|other| other.found.name == item.found.name)
    };
    for (side, mine, others) in [
        ("published, consumed by none", &publishers, &consumers),
        ("consumed, published by none", &consumers, &publishers),
    ] {
        for item in mine.iter().filter(|item| alone(item, others)) {
            linked.loose(
                item.repo,
                format!("{} {side}", item.found.name),
                item.at(),
                false,
            );
        }
    }
}

fn addressed(
    items: &[Located],
    repositories: &[Repository],
) -> Vec<(usize, usize, String, String)> {
    let keys: Vec<String> = repositories
        .iter()
        .map(|repository| key(&repository.name))
        .collect();
    let mut found = Vec::new();
    for item in items.iter().filter(|item| item.found.kind == Kind::Address) {
        let wanted = key(&item.found.name);
        let to = keys
            .iter()
            .position(|known| !known.is_empty() && *known == wanted);
        if let Some(to) = to.filter(|to| *to != item.repo) {
            found.push((item.repo, to, item.found.name.clone(), item.at()));
        }
    }
    found
}

fn addresses(found: &[(usize, usize, String, String)], linked: &mut Linked) {
    for (from, to, name, at) in found {
        let known = linked
            .connections
            .iter()
            .any(|connection| connection.from == *from && connection.to == *to);
        if !known {
            linked.add(Connection {
                from: *from,
                to: *to,
                what: format!("address {name}"),
                read: false,
                from_at: at.clone(),
                to_at: String::new(),
                more: 0,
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
    let found = addressed(items, repositories);
    let pairs: Vec<(usize, usize)> = found.iter().map(|(from, to, _, _)| (*from, *to)).collect();
    super::paths::routes(items, &pairs, &mut linked);
    channels(items, &mut linked);
    addresses(&found, &mut linked);
    contracts(items, repositories, &mut linked);
    linked
}
