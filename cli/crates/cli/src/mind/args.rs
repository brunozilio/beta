use words::tr;

const MODEL: &str = "model";
const HELP: [&str; 3] = ["help", "--help", "-h"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Help,
    Download,
    Serve(Option<String>),
}

fn usage() -> String {
    tr!(
        "usage: {0} model download | {0} model serve [--address <host:port>]; {0} model --help explains each one",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [MODEL] => Ok(Some(Asked::Help)),
        [MODEL, help] if HELP.contains(help) => Ok(Some(Asked::Help)),
        [MODEL, "download"] => Ok(Some(Asked::Download)),
        [MODEL, "serve"] => Ok(Some(Asked::Serve(None))),
        [MODEL, "serve", "--address", address] => {
            Ok(Some(Asked::Serve(Some((*address).to_string()))))
        }
        [MODEL, ..] => Err(usage()),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests;
