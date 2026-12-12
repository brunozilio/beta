use sys::tr;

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
mod tests {
    use super::{Asked, Target, asked};

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn a_bare_mail_or_a_help_flag_asks_for_the_help() {
        for asked_for in ["mail", "mail help", "mail --help", "mail -h"] {
            assert_eq!(
                asked(&words(asked_for)),
                Ok(Some(Asked::Help)),
                "{asked_for}"
            );
        }
    }

    #[test]
    fn other_commands_are_not_mail() {
        assert_eq!(asked(&words("init")), Ok(None));
        assert_eq!(asked(&[]), Ok(None));
    }

    #[test]
    fn send_takes_one_target_a_sender_and_the_rest_as_the_message() {
        let sent = asked(&words("mail send --worktree a/b --from ci rebase now")).unwrap();
        assert_eq!(
            sent,
            Some(Asked::Send {
                to: Target::Worktree("a/b".to_string()),
                from: "ci".to_string(),
                text: "rebase now".to_string(),
            })
        );
        let plain = asked(&words("mail send --to 1-a hi")).unwrap();
        assert!(matches!(plain, Some(Asked::Send { from, .. }) if from == "terminal"));
        for wrong in [
            "mail send hi",
            "mail send --to 1-a --worktree w hi",
            "mail send --to 1-a",
            "mail send --to",
            "mail send --to 1-a --loud hi",
            "mail shout",
            "mail help me",
        ] {
            assert!(
                asked(&words(wrong)).unwrap_err().contains("usage"),
                "{wrong}"
            );
        }
    }

    #[test]
    fn list_and_read_take_only_their_flags() {
        assert_eq!(
            asked(&words("mail list --json")),
            Ok(Some(Asked::List {
                json: true,
                here: false,
            }))
        );
        assert_eq!(
            asked(&words("mail list --here")),
            Ok(Some(Asked::List {
                json: false,
                here: true,
            }))
        );
        assert_eq!(
            asked(&words("mail read --as ci --follow")),
            Ok(Some(Asked::Read {
                name: "ci".to_string(),
                follow: true,
                json: false,
            }))
        );
        assert!(asked(&words("mail list extra")).is_err());
        assert!(asked(&words("mail read extra")).is_err());
    }
}
