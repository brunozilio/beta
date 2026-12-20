use super::cloud;
use super::far;
use commands::views::cloud::address;
use words::tr;

const CONNECT: &str = "connect";
const DISCONNECT: &str = "disconnect";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    pub destination: String,
    pub identity: Option<String>,
    pub folder: String,
    pub resume: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Connect(Wanted),
    Disconnect,
}

fn help() -> String {
    tr!(
        "{0} connect <address> [folder] opens a session on a server from this terminal, signing in through the browser the first time, and {0} connect alone goes back to it; {0} connect <user@server> [folder] does it over SSH, with -i <key> to pick the key; --resume <id> continues a session; {0} disconnect leaves the server and forgets it.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    match args {
        [first, rest @ ..] if first == CONNECT => wanted(rest).map(Asked::Connect).map(Some),
        [first] if first == DISCONNECT => Ok(Some(Asked::Disconnect)),
        [first, ..] if first == DISCONNECT => Err(help()),
        _ => Ok(None),
    }
}

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let mut wanted = Wanted::default();
    let mut plain = Vec::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-i" => wanted.identity = Some(words.next().ok_or_else(help)?.clone()),
            "--resume" => wanted.resume = words.next().ok_or_else(help)?.clone(),
            option if option.starts_with('-') => return Err(help()),
            _ => plain.push(word.clone()),
        }
    }
    let mut plain = plain.into_iter();
    wanted.destination = plain.next().unwrap_or_default();
    wanted.folder = plain.next().unwrap_or_default();
    let odd = |c: char| c.is_whitespace() || c.is_control();
    if plain.next().is_some() || wanted.destination.contains(odd) {
        return Err(help());
    }
    Ok(wanted)
}

impl Wanted {
    fn over_ssh(&self) -> bool {
        let to = &self.destination;
        let named = to.contains("://") || to.contains('.') || to.is_empty();
        self.identity.is_some() || to.contains('@') || !named
    }
}

pub fn run(home: &str, asked: Asked) -> Result<(), String> {
    match asked {
        Asked::Connect(wanted) if wanted.destination.is_empty() && wanted.identity.is_some() => {
            Err(help())
        }
        Asked::Connect(wanted) if wanted.over_ssh() => far::run(home, wanted),
        Asked::Connect(wanted) => {
            let to = match wanted.destination.as_str() {
                "" => None,
                given => Some(address(given)?),
            };
            cloud::run(home, to.as_deref(), &wanted)
        }
        Asked::Disconnect => cloud::leave(home),
    }
}

#[cfg(test)]
mod tests;
