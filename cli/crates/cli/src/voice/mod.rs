mod args;
pub mod files;
pub mod live;

pub use args::{Asked, Saying, asked};

use apple::audio::Speaker;
use files::{HEARING, NAMES, SPEAKING};
use speech::{Manner, RATE, Voice};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;
use words::tr;

const AT_ONCE: usize = 300;

fn help() -> String {
    tr!(
        "{0} voice reads text aloud in Brazilian Portuguese and hears what you say, on this Mac and without the internet. In a conversation, /voice talks with the agent out loud.\n\n{0} voice download\n  Downloads the voices and the hearing once, about 2.9 GB.\n\n{0} voice say [--voice <name>] [--to <file.wav>] <text>\n  Says the text. With - in place of the text, it reads what comes from another command. --to keeps the sound in a file instead of playing it. The voices are {1}; the first one is used when none is named.",
        sys::brand::name(),
        NAMES.join(", ")
    )
}

pub(crate) fn fetched(url: &str, to: &Path, bytes: u64) -> Result<(), String> {
    let status = Command::new("curl")
        .args(["--fail", "--location", "--progress-bar"])
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args(["--max-filesize", &bytes.to_string(), "--output"])
        .arg(to)
        .arg(url)
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        _ => Err(tr!(
            "cannot download {}; check the connection and try again",
            url
        )),
    }
}

fn given(saying: &Saying) -> Result<String, String> {
    if let Some(text) = &saying.text {
        return Ok(text.clone());
    }
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| tr!("cannot read the text: {}", error))?;
    Ok(text)
}

fn said(
    voice: &Voice,
    text: &str,
    mut heard: impl FnMut(Vec<f32>) -> Result<(), String>,
) -> Result<(), String> {
    for part in speech::parts(text, AT_ONCE.min(voice.longest())) {
        heard(voice.say(&part, Manner::default())?)?;
    }
    Ok(())
}

fn say(home: &Path, saying: &Saying) -> Result<(), String> {
    let folder = files::folder(home, &SPEAKING);
    if !files::ready(&folder, SPEAKING.files) {
        return Err(tr!(
            "the voices are not on this Mac yet; run {} voice download",
            sys::brand::name()
        ));
    }
    let text = given(saying)?;
    let voice = Voice::open(&folder, &saying.voice)?;
    let Some(to) = &saying.to else {
        let speaker = Speaker::open(RATE)?;
        said(&voice, &text, |samples| speaker.play(&samples))?;
        return speaker.finish();
    };
    let mut all = Vec::new();
    said(&voice, &text, |samples| {
        all.extend(samples);
        Ok(())
    })?;
    std::fs::write(to, speech::wave(&all, RATE))
        .map_err(|error| tr!("cannot keep {0}: {1}", to, error))
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let mut out = std::io::stdout();
    let home = crate::app::startup::home()?;
    let home = Path::new(&home);
    match asked {
        Asked::Help => {
            let _ = writeln!(out, "{}", help());
            Ok(())
        }
        Asked::Download => {
            for model in [SPEAKING, HEARING] {
                files::download(&files::folder(home, &model), &model, &fetched)?;
            }
            let name = sys::brand::name();
            let _ = writeln!(
                out,
                "{}",
                tr!("the voices are ready; try {} voice say", name)
            );
            Ok(())
        }
        Asked::Say(saying) => say(home, saying),
    }
}
