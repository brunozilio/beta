use words::tr;

const MAIL: &str = "mail";
const TERMINAL: &str = "terminal";
const HELP: [&str; 3] = ["help", "--help", "-h"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Session(String),
    Worktree(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Help,
    List {
        json: bool,
        here: bool,
    },
    Send {
        to: Target,
        from: String,
        text: String,
    },
    Read {
        name: String,
        follow: bool,
        json: bool,
    },
}

fn usage() -> String {
    tr!(
        "usage: {0} mail list [--here] [--json] | {0} mail send (--to <session> | --worktree <path>) [--from <name>] <message> | {0} mail read [--as <name>] [--follow] [--json]; {0} mail --help explains each one",
        sys::brand::name()
    )
}

struct Flags<'a> {
    values: Vec<(&'a str, &'a str)>,
    switches: Vec<&'a str>,
    words: Vec<&'a str>,
}

fn flags<'a>(rest: &[&'a str]) -> Result<Flags<'a>, String> {
    const VALUED: [&str; 4] = ["--to", "--worktree", "--from", "--as"];
    const SWITCHES: [&str; 3] = ["--json", "--follow", "--here"];
    let mut found = Flags {
        values: Vec::new(),
        switches: Vec::new(),
        words: Vec::new(),
    };
    let mut each = rest.iter();
    while let Some(word) = each.next() {
        if VALUED.contains(word) {
            let value = each.next().ok_or_else(usage)?;
            found.values.push((word, value));
        } else if SWITCHES.contains(word) {
            found.switches.push(word);
        } else if word.starts_with("--") {
            return Err(usage());
        } else {
            found.words.push(word);
        }
    }
    Ok(found)
}

impl Flags<'_> {
    fn value(&self, name: &str) -> Option<String> {
        let found = self.values.iter().find(|(flag, _)| *flag == name);
        found.map(|(_, value)| value.to_string())
    }

    fn on(&self, name: &str) -> bool {
        self.switches.contains(&name)
    }
}

fn send(found: &Flags) -> Result<Asked, String> {
    let to = match (found.value("--to"), found.value("--worktree")) {
        (Some(id), None) => Target::Session(id),
        (None, Some(path)) => Target::Worktree(path),
        _ => return Err(usage()),
    };
    let text = found.words.join(" ");
    if text.trim().is_empty() {
        return Err(usage());
    }
    let from = found
        .value("--from")
        .unwrap_or_else(|| TERMINAL.to_string());
    Ok(Asked::Send { to, from, text })
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some((&MAIL, rest)) = words.split_first() else {
        return Ok(None);
    };
    let Some((&action, rest)) = rest.split_first() else {
        return Ok(Some(Asked::Help));
    };
    if HELP.contains(&action) && rest.is_empty() {
        return Ok(Some(Asked::Help));
    }
    let found = flags(rest)?;
    let asked = match action {
        "list" if found.values.is_empty() && found.words.is_empty() => Asked::List {
            json: found.on("--json"),
            here: found.on("--here"),
        },
        "send" => send(&found)?,
        "read" if found.words.is_empty() => Asked::Read {
            name: found.value("--as").unwrap_or_else(|| TERMINAL.to_string()),
            follow: found.on("--follow"),
            json: found.on("--json"),
        },
        _ => return Err(usage()),
    };
    Ok(Some(asked))
}

#[cfg(test)]
mod tests;
