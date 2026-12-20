use super::files::{LEAD, NAMES};
use words::tr;

const VOICE: &str = "voice";
const HELP: [&str; 3] = ["help", "--help", "-h"];
const FROM_INPUT: &str = "-";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saying {
    pub text: Option<String>,
    pub voice: String,
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Help,
    Download,
    Say(Saying),
}

fn usage() -> String {
    tr!(
        "usage: {0} voice download | {0} voice say [--voice <name>] [--to <file.wav>] <text>; {0} voice --help explains each one",
        sys::brand::name()
    )
}

fn saying(rest: &[&str]) -> Result<Saying, String> {
    let (mut voice, mut to, mut said) = (LEAD.to_string(), None, Vec::new());
    let mut each = rest.iter();
    while let Some(word) = each.next() {
        match *word {
            "--voice" => voice = each.next().ok_or_else(usage)?.to_string(),
            "--to" => to = Some(each.next().ok_or_else(usage)?.to_string()),
            word if word.starts_with("--") => return Err(usage()),
            word => said.push(word),
        }
    }
    if !NAMES.contains(&voice.as_str()) {
        return Err(tr!(
            "no voice is called {0}; the voices are {1}",
            voice,
            NAMES.join(", ")
        ));
    }
    let text = match said.as_slice() {
        [FROM_INPUT] => None,
        _ => Some(said.join(" ")),
    };
    if text.as_ref().is_some_and(|text| text.trim().is_empty()) {
        return Err(usage());
    }
    Ok(Saying { text, voice, to })
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [VOICE] => Ok(Some(Asked::Help)),
        [VOICE, word] if HELP.contains(word) => Ok(Some(Asked::Help)),
        [VOICE, "download"] => Ok(Some(Asked::Download)),
        [VOICE, "say", rest @ ..] => Ok(Some(Asked::Say(saying(rest)?))),
        [VOICE, ..] => Err(usage()),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests;
