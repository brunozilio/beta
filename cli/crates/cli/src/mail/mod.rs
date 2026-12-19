mod args;

pub use args::{Asked, Target, asked};

use builtin::mail::{Letter, Mail, Peer};
use builtin::store::JsonFiles;
use json::Value;
use sdk::ports::{Clock, Random};
use std::io::Write;
use std::path::Path;
use words::tr;

const MINUTE_MS: i64 = 60_000;
const REFRESH_MS: i64 = 30_000;

pub struct Post<'a> {
    pub mail: Mail<'a>,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub store: &'a JsonFiles<'a>,
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let (store, _) = crate::app::startup::stores(&home);
    let post = Post {
        mail: Mail {
            files: &local::files::Files,
            home: &home,
        },
        clock: &local::clock::Clock,
        random: &local::random::Random,
        store: &store,
    };
    let mut out = std::io::stdout();
    match asked {
        Asked::Help => {
            let _ = writeln!(out, "{}", help());
            Ok(())
        }
        Asked::List { json, here } => {
            let folder = std::env::current_dir().map_err(|problem| problem.to_string())?;
            let here = here.then(|| folder.to_string_lossy().to_string());
            list(&post, (*json, here.as_deref()), &mut out)
        }
        Asked::Send { to, from, text } => send(&post, (to, from, text), &mut out),
        Asked::Read { name, follow, json } => read(&post, name, (*follow, *json), &mut out),
    }
}

pub fn help() -> String {
    tr!(
        "{0} mail talks to the agents of {0} sessions from outside a session: from a terminal, a script or an agent of another program.\n\n{0} mail list [--here] [--json]\n  Every session known on this machine: its id, open or closed, the task of its worktree, its workspace, when it was last active and its title. A closed session stays listed for a week. --here keeps the sessions of the current folder.\n\n{0} mail send (--to <session> | --worktree <path>) [--from <name>] <message>\n  Leaves a letter for a session's agent. --worktree finds the session that works in that worktree, a folder under {1}/worktrees/. A closed session gets the letter when it is resumed. --from is the name the agent answers to, terminal by default.\n\n{0} mail read [--as <name>] [--follow] [--json]\n  Prints the answers sent to that name, each once. --follow keeps waiting for more until it is stopped; --json prints one JSON object per line.\n\nThe agent reads a letter as coming from another agent, never as the person's approval, and answers with its SendMessage tool.",
        sys::brand::name(),
        toolbox::brand::folder()
    )
}

fn state(peer: &Peer) -> &'static str {
    match (peer.outside, peer.open) {
        (true, _) => tr!("outside"),
        (false, true) => tr!("open"),
        (false, false) => tr!("closed"),
    }
}

fn near(workspace: &str, folder: &str) -> bool {
    let under = |inner: &str, outer: &str| inner.starts_with(&format!("{outer}/"));
    !workspace.is_empty()
        && (workspace == folder || under(folder, workspace) || under(workspace, folder))
}

fn peer_json(peer: &Peer, title: Option<&str>) -> String {
    let task = peer
        .task
        .as_deref()
        .map_or(Value::Null, |task| Value::String(task.to_string()));
    let fields = vec![
        ("id".to_string(), Value::String(peer.id.clone())),
        ("open".to_string(), Value::Bool(peer.open)),
        ("outside".to_string(), Value::Bool(peer.outside)),
        ("task".to_string(), task),
        (
            "workspace".to_string(),
            Value::String(peer.workspace.clone()),
        ),
        ("seen".to_string(), Value::Number(peer.seen as f64)),
        (
            "title".to_string(),
            title.map_or(Value::Null, |title| Value::String(title.to_string())),
        ),
    ];
    Value::Object(fields).to_json()
}

pub fn list(
    post: &Post,
    (json, here): (bool, Option<&str>),
    out: &mut dyn Write,
) -> Result<(), String> {
    let now = post.clock.now_ms();
    let everyone = post.mail.everyone(now).into_iter();
    let shown: Vec<Peer> = everyone
        .filter(|peer| here.is_none_or(|folder| near(&peer.workspace, folder)))
        .collect();
    if shown.is_empty() && !json {
        let _ = writeln!(out, "{}", tr!("no session is known yet"));
    }
    for peer in shown {
        let title = post.store.title(&peer.id).filter(|title| !title.is_empty());
        let line = match json {
            true => peer_json(&peer, title.as_deref()),
            false => {
                format!(
                    "{}  {}  {}  {}  {}",
                    peer.id,
                    state(&peer),
                    peer.task.as_deref().unwrap_or("-"),
                    if peer.workspace.is_empty() {
                        "-"
                    } else {
                        &peer.workspace
                    },
                    tr!("{} min ago", (now - peer.seen).max(0) / MINUTE_MS)
                ) + &title.map(|title| format!("  {title}")).unwrap_or_default()
            }
        };
        let _ = writeln!(out, "{line}");
    }
    Ok(())
}

fn owner(post: &Post, path: &str) -> Result<String, String> {
    let full = std::fs::canonicalize(path).map_err(|_| tr!("{} is not a folder", path))?;
    let task = full
        .file_name()
        .map(|name| name.to_string_lossy().to_string());
    let holder = full.parent().filter(|folder| folder.ends_with("worktrees"));
    let root = holder.and_then(Path::parent).and_then(Path::parent);
    let (Some(task), Some(root)) = (task, root) else {
        return Err(tr!(
            "{} is not a worktree: its folder is not inside a worktrees folder",
            path
        ));
    };
    let root = root.to_string_lossy();
    let found = post.mail.owner(&root, &task, post.clock.now_ms());
    found.map(|peer| peer.id).ok_or_else(|| {
        tr!(
            "no session of {0} owns the worktree {1}; {0} mail list shows the sessions and their tasks",
            sys::brand::name(),
            path
        )
    })
}

pub fn send(
    post: &Post,
    (to, from, text): (&Target, &str, &str),
    out: &mut dyn Write,
) -> Result<(), String> {
    let id = match to {
        Target::Session(id) => id.clone(),
        Target::Worktree(path) => owner(post, path)?,
    };
    let now = post.clock.now_ms();
    post.mail.enrol(from, now)?;
    let letter = Letter {
        from: from.to_string(),
        text: text.to_string(),
        outside: true,
    };
    let name = format!("{:013}-{}", now.max(0), post.random.token(6));
    let said = match post.mail.send(&letter, &id, &name)? {
        true => tr!(
            "sent to {}; its agent reads it with its next message or tool call",
            id
        ),
        false => tr!(
            "sent to {}, which is closed; its agent reads it when the session is resumed",
            id
        ),
    };
    let reply = tr!(
        "answers come to {0}: {1} mail read --as {0} --follow",
        from,
        sys::brand::name()
    );
    let _ = writeln!(out, "{said}\n{reply}");
    Ok(())
}

fn shown(letter: &Letter, json: bool) -> String {
    match json {
        true => Value::Object(vec![
            ("from".to_string(), Value::String(letter.from.clone())),
            ("text".to_string(), Value::String(letter.text.clone())),
        ])
        .to_json(),
        false => format!("{}\n{}\n", tr!("from {}:", letter.from), letter.text),
    }
}

pub fn read(
    post: &Post,
    name: &str,
    (follow, json): (bool, bool),
    out: &mut dyn Write,
) -> Result<(), String> {
    let mut refreshed: Option<i64> = None;
    loop {
        let now = post.clock.now_ms();
        if refreshed.is_none_or(|last| now - last >= REFRESH_MS) {
            post.mail.enrol(name, now)?;
            refreshed = Some(now);
        }
        let letters = post.mail.take(name);
        for letter in &letters {
            let _ = writeln!(out, "{}", shown(letter, json));
        }
        let _ = out.flush();
        if !follow {
            if letters.is_empty() && !json {
                let _ = writeln!(out, "{}", tr!("no letters for {}", name));
            }
            return Ok(());
        }
        post.clock.sleep(1);
    }
}

#[cfg(test)]
mod tests;
