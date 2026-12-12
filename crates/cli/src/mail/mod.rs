mod args;

pub use args::{Asked, Target, asked};

use harness::mail::{Letter, Mail, Peer};
use json::Value;
use sdk::ports::{Clock, Random};
use std::io::Write;
use std::path::Path;
use sys::tr;

const MINUTE_MS: i64 = 60_000;
const REFRESH_MS: i64 = 30_000;

pub struct Post<'a> {
    pub mail: Mail<'a>,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let post = Post {
        mail: Mail {
            files: &local::files::Files,
            home: &home,
        },
        clock: &local::clock::Clock,
        random: &local::random::Random,
    };
    let mut out = std::io::stdout();
    match asked {
        Asked::List { json } => list(&post, *json, &mut out),
        Asked::Send { to, from, text } => send(&post, (to, from, text), &mut out),
        Asked::Read { name, follow, json } => read(&post, name, (*follow, *json), &mut out),
    }
}

fn state(peer: &Peer) -> &'static str {
    match (peer.outside, peer.open) {
        (true, _) => tr!("outside"),
        (false, true) => tr!("open"),
        (false, false) => tr!("closed"),
    }
}

fn peer_json(peer: &Peer) -> String {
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
    ];
    Value::Object(fields).to_json()
}

pub fn list(post: &Post, json: bool, out: &mut dyn Write) -> Result<(), String> {
    let now = post.clock.now_ms();
    let everyone = post.mail.everyone(now);
    if everyone.is_empty() && !json {
        let _ = writeln!(out, "{}", tr!("no session is known yet"));
    }
    for peer in everyone {
        let line = match json {
            true => peer_json(&peer),
            false => format!(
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
            ),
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
