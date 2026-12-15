use builtin::workflows::COMMAND;
use json::Value;
use words::tr;

const HELP: [&str; 3] = ["help", "--help", "-h"];

#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Help,
    List,
    Status(String),
    Check {
        name: String,
        folder: Option<String>,
    },
    Run {
        name: String,
        input: Value,
        run: Option<String>,
        folder: Option<String>,
    },
    Resume(String),
    Signal {
        run: String,
        name: String,
        payload: Value,
    },
    Cancel {
        run: String,
        reason: String,
    },
}

pub fn usage() -> String {
    tr!(
        "usage: {0} workflow list | status <run> | check <name> [--folder <path>] | run <name> [--input <json>] [--run <id>] [--folder <path>] | resume <run> | signal <run> <name> [--payload <json>] | cancel <run> [--reason <text>]; {0} workflow --help explains each one",
        sys::brand::name()
    )
}

struct Given<'a> {
    values: Vec<(&'a str, &'a str)>,
    words: Vec<&'a str>,
}

impl Given<'_> {
    fn value(&self, name: &str) -> Option<String> {
        let found = self.values.iter().find(|(flag, _)| *flag == name);
        found.map(|(_, value)| value.to_string())
    }

    fn json(&self, name: &str) -> Result<Value, String> {
        match self.value(name) {
            None => Ok(Value::Null),
            Some(text) => json::parse(&text)
                .map_err(|_| format!("{name} takes JSON, such as '{{\"version\":\"1.2\"}}'")),
        }
    }

    fn only(&self, count: usize) -> Result<Vec<String>, String> {
        match self.words.len() == count {
            true => Ok(self.words.iter().map(|word| word.to_string()).collect()),
            false => Err(usage()),
        }
    }
}

fn given<'a>(rest: &[&'a str], allowed: &[&str]) -> Result<Given<'a>, String> {
    let mut found = Given {
        values: Vec::new(),
        words: Vec::new(),
    };
    let mut each = rest.iter();
    while let Some(word) = each.next() {
        if allowed.contains(word) {
            let value = each.next().ok_or_else(usage)?;
            if found.values.iter().any(|(flag, _)| flag == word) {
                return Err(usage());
            }
            found.values.push((word, value));
        } else if word.starts_with("--") {
            return Err(usage());
        } else {
            found.words.push(word);
        }
    }
    Ok(found)
}

fn action(action: &str, rest: &[&str]) -> Result<Asked, String> {
    let asked = match action {
        "list" => {
            given(rest, &[])?.only(0)?;
            Asked::List
        }
        "status" => Asked::Status(given(rest, &[])?.only(1)?.remove(0)),
        "resume" => Asked::Resume(given(rest, &[])?.only(1)?.remove(0)),
        "check" => {
            let found = given(rest, &["--folder"])?;
            Asked::Check {
                name: found.only(1)?.remove(0),
                folder: found.value("--folder"),
            }
        }
        "run" => {
            let found = given(rest, &["--input", "--run", "--folder"])?;
            Asked::Run {
                name: found.only(1)?.remove(0),
                input: found.json("--input")?,
                run: found.value("--run"),
                folder: found.value("--folder"),
            }
        }
        "signal" => {
            let found = given(rest, &["--payload"])?;
            let mut words = found.only(2)?;
            Asked::Signal {
                run: words.remove(0),
                name: words.remove(0),
                payload: found.json("--payload")?,
            }
        }
        "cancel" => {
            let found = given(rest, &["--reason"])?;
            Asked::Cancel {
                run: found.only(1)?.remove(0),
                reason: found.value("--reason").unwrap_or_default(),
            }
        }
        _ => return Err(usage()),
    };
    Ok(asked)
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some((&first, rest)) = words.split_first() else {
        return Ok(None);
    };
    if first != COMMAND {
        return Ok(None);
    }
    let Some((&word, rest)) = rest.split_first() else {
        return Ok(Some(Asked::Help));
    };
    if HELP.contains(&word) && rest.is_empty() {
        return Ok(Some(Asked::Help));
    }
    action(word, rest).map(Some)
}

#[cfg(test)]
mod tests;
