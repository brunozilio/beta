use super::AGENT;
use super::cutting::left_out;
use super::frames::{EXIT, PRINTED, frame};

const UNSAID: &str = "This step did not work. The agent was told why and goes on from there.";
const COMMANDS: [&str; 4] = ["Bash", "REPL", "TaskOutput", "TaskStop"];
const SPEAKS: [&str; 9] = [
    "Write",
    "Edit",
    "NotebookEdit",
    "Monitor",
    "TodoWrite",
    "SendMessage",
    "RunSlashCommand",
    "ReviewMap",
    "CronDelete",
];
const OTHERS: [&str; 5] = [
    AGENT,
    "ConnectorGet",
    "ConnectorPost",
    "ConnectorCall",
    "ConnectorAttach",
];
fn lined(language: &str, line: &str) -> Option<String> {
    let exit = line
        .strip_prefix(EXIT)
        .and_then(|rest| rest.strip_suffix(':'));
    if let Some(status) = exit {
        let said = words::tr_in(language, "It ended with status {}:");
        return Some(words::fill(said, &[&status]));
    }
    let Some(line) = line.strip_suffix(PRINTED) else {
        return words::reason(language, line);
    };
    let printed = words::tr_in(language, "It had shown this before:");
    Some(format!("{}. {printed}", words::reason(language, line)?))
}

fn framed(language: &str, words: &str, every: bool) -> Option<String> {
    let last = words.split('\n').count() - 1;
    let line = |(at, line): (usize, &str)| {
        let ours = ((every || at == 0 || at == last) && frame(line)) || left_out(line);
        let said = ours.then(|| lined(language, line)).flatten();
        said.unwrap_or_else(|| line.to_string())
    };
    let said: Vec<String> = words.split('\n').enumerate().map(line).collect();
    let said = said.join("\n");
    (said != words).then_some(said)
}

pub(super) fn outcome(language: &str, (name, words): (&str, &str), failed: bool) -> Option<String> {
    if words.is_empty() {
        return None;
    }
    let command = COMMANDS.contains(&name);
    let whole = failed && (!command || !words.contains('\n')) && !words.starts_with(EXIT);
    let said = match whole || SPEAKS.contains(&name) {
        true => words::reason(language, words),
        false => None,
    };
    let said = said.or_else(|| framed(language, words, command));
    let unsaid = || {
        let ours = whole && !OTHERS.contains(&name);
        ours.then(|| words::tr_in(language, UNSAID).to_string())
    };
    said.or_else(unsaid)
}
