use super::found::Kind;
use super::link::{Connection, Linked, Located, Loose, Repository};
use super::setup;

const LEGEND: &str = "[read]: both ends are written literally in the code. [inferred]: matched by part of a path, an address, a variable or a name; confirm it before you rely on it.";
const DETAILED: [(Kind, &str); 5] = [
    (Kind::Exposes, "exposes"),
    (Kind::Calls, "calls"),
    (Kind::Publishes, "publishes"),
    (Kind::Consumes, "consumes"),
    (Kind::Contract, "declares contract"),
];

pub struct View<'a> {
    pub folder: &'a str,
    pub repositories: &'a [Repository],
    pub items: &'a [Located],
    pub linked: &'a Linked,
    pub focus: Option<usize>,
    pub notes: &'a [String],
}

fn count(view: &View, repo: usize, kind: Kind) -> usize {
    view.items
        .iter()
        .filter(|item| item.repo == repo && item.found.kind == kind)
        .count()
}

fn summary(view: &View, repo: usize) -> String {
    let repository = &view.repositories[repo];
    let stacks = match repository.stacks.is_empty() {
        true => "no source in the six stacks".to_string(),
        false => repository.stacks.join(", "),
    };
    format!(
        "- {} ({stacks}): exposes {} routes, calls {}, publishes {}, consumes {}",
        repository.name,
        count(view, repo, Kind::Exposes),
        count(view, repo, Kind::Calls),
        count(view, repo, Kind::Publishes),
        count(view, repo, Kind::Consumes)
    )
}

fn connection(view: &View, link: &Connection) -> String {
    let name = |repo: usize| view.repositories[repo].name.as_str();
    let certainty = if link.read { "read" } else { "inferred" };
    let target = match link.to_at.is_empty() {
        true => String::new(),
        false => format!(" -> {}", link.to_at),
    };
    format!(
        "- {} -> {}: {} [{certainty}] {}{target}{}",
        name(link.from),
        name(link.to),
        link.what,
        link.from_at,
        more(link.more)
    )
}

fn more(count: usize) -> String {
    match count {
        0 => String::new(),
        count => format!(" (+{count} more)"),
    }
}

fn loosely(view: &View, calls: bool) -> Vec<String> {
    let mine =
        |item: &&Loose| item.call == calls && view.focus.is_none_or(|focus| item.repo == focus);
    view.linked
        .loose
        .iter()
        .filter(mine)
        .map(|item| format!("- {} at {}{}", item.what, item.at, more(item.more)))
        .collect()
}

fn section(lines: &mut Vec<String>, title: &str, body: Vec<String>) {
    if body.is_empty() {
        return;
    }
    lines.push(String::new());
    lines.push(title.to_string());
    lines.extend(body);
}

fn details(view: &View, repo: usize, lines: &mut Vec<String>) {
    for (kind, label) in DETAILED {
        let body = view
            .items
            .iter()
            .filter(|item| item.repo == repo && item.found.kind == kind)
            .map(|item| {
                let method = match item.found.method.is_empty() {
                    true => String::new(),
                    false => format!("{} ", item.found.method),
                };
                format!("- {method}{} at {}", item.found.name, item.at())
            })
            .collect();
        section(
            lines,
            &format!("{} {label}", view.repositories[repo].name),
            body,
        );
    }
}

fn loose(view: &View, lines: &mut Vec<String>) {
    section(
        lines,
        "Calls no repository of the workspace exposes (an outside service, or a path built at run time)",
        loosely(view, true),
    );
    section(
        lines,
        "Topics, queues and message types with one side only in the workspace",
        loosely(view, false),
    );
    let mine = |text: &&String| {
        view.focus
            .is_none_or(|focus| text.contains(&view.repositories[focus].name))
    };
    let shared = view
        .linked
        .shared
        .iter()
        .filter(mine)
        .map(|text| format!("- {text} [inferred]"))
        .collect();
    section(
        lines,
        "Contracts declared in more than one repository",
        shared,
    );
}

pub fn render(view: &View, budget: usize) -> String {
    let mut lines = vec![
        format!(
            "Service map of {}, read from the files just now, so it is current: {} repositories.",
            view.folder,
            view.repositories.len()
        ),
        LEGEND.to_string(),
    ];
    let shown: Vec<usize> = (0..view.repositories.len())
        .filter(|repo| view.focus.is_none_or(|focus| focus == *repo))
        .collect();
    section(
        &mut lines,
        "Repositories",
        shown
            .iter()
            .flat_map(|repo| {
                [
                    summary(view, *repo),
                    setup::line(&view.repositories[*repo].setup),
                ]
            })
            .collect(),
    );
    let links = view.linked.connections.iter().filter(|link| {
        view.focus
            .is_none_or(|focus| link.from == focus || link.to == focus)
    });
    section(
        &mut lines,
        "Connections",
        links.map(|link| connection(view, link)).collect(),
    );
    loose(view, &mut lines);
    if let Some(repo) = view.focus {
        section(
            &mut lines,
            &format!(
                "{} setup, read from its files; the commands are what its build files imply, none was run",
                view.repositories[repo].name
            ),
            setup::lines(&view.repositories[repo].setup),
        );
        details(view, repo, &mut lines);
    }
    section(
        &mut lines,
        "Notes",
        view.notes.iter().map(|note| format!("- {note}")).collect(),
    );
    fit(lines, budget)
}

fn fit(lines: Vec<String>, budget: usize) -> String {
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if out.len() + line.len() + 1 > budget {
            let left = lines.len() - index;
            out.push_str(&format!(
                "... {left} more lines; pass repository to see one in full, or a larger tokens."
            ));
            return out;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_string()
}
