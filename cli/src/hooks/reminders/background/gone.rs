use sdk::ports::Shell;
use sdk::{Block, Message};
use std::collections::BTreeSet;

const PREFIX: &str = "bg_";
const STARTED: [&str; 2] = ["Started ", "Monitoring "];

fn number(word: &str) -> Option<u64> {
    word.strip_prefix(PREFIX)?.parse().ok()
}

fn numbers(text: &str) -> impl Iterator<Item = u64> + '_ {
    text.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
        .filter_map(number)
}

fn named(block: &Block) -> Vec<u64> {
    match block {
        Block::Text(text) => numbers(text).collect(),
        Block::ToolResult { content, .. } => {
            let started = STARTED.iter().find_map(|word| content.strip_prefix(word));
            started
                .and_then(|rest| numbers(rest).next())
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

pub(super) fn told(shell: &dyn Shell, messages: &[Message]) -> Option<String> {
    let jobs = shell.jobs();
    let kept: BTreeSet<u64> = jobs.iter().filter_map(|job| number(&job.id)).collect();
    let blocks = messages.iter().flat_map(|message| &message.blocks);
    let named: BTreeSet<u64> = blocks.flat_map(named).collect();
    let gone: Vec<String> = named
        .difference(&kept)
        .map(|each| format!("{PREFIX}{each}"))
        .collect();
    (!gone.is_empty()).then(|| {
        format!(
            "This conversation was opened again in a new process, and the background commands it had started are gone, with the output not read yet: {}. Do not read or stop them with TaskOutput or TaskStop. Check what each one left done and start again, with Bash and run_in_background: true, only what is still needed; ids are counted from the start again, so a new command may get an id used before.",
            gone.join(", ")
        )
    })
}
