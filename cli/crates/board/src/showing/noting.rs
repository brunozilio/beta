use crate::card::spoken;
use crate::jira::{MARK, NAME};
use crate::value::{object, set, string, text};
use json::Value;

pub const MEMORY: &str = "memory";
const ABOUT: &str = "about";
const QUIET: &str = "quiet";
const SAVED: &str = "Saved to {}'s memory: {}";
const ISSUE: &str = "issue";
const FINISHED: &str = "Finished";
const BEFORE: [(&str, &str); 2] = [
    (QUIET, "Older tool outputs were hidden to save room{}"),
    (
        "done",
        "Finished. With no repository there is no pull request: {}",
    ),
];
const LOOKS: [(&str, &[&str]); 12] = [
    (
        QUIET,
        &[
            "Background command {} ({}) exited with status {}",
            "monitor {} ({}): {} new line{}",
            "Compaction skipped: {}",
            "The review map was not kept: {}",
            "The review map named {}, which is not among the task's changes{}",
            "A capture was left out of the review map: {}",
            "A hook changed the arguments of {} into text that is not JSON{}",
            "A hook's groups for these calls do not name each call exactly once{}",
            "A hook's replacement of the conversation was not used: {}",
            "The {} hook also answered messages at {}; only the first answer is used",
            "The {} hook failed at {}: {}",
            "The {} hook asked for work at {}, while the model answers; {}",
            "The {} hook asked for work: {}",
            "The {} call the {} hook asked for at {} failed: {}",
            "The hook agent {} failed: {}",
            "The context window was nearly full; the older conversation was summarized.",
            "Working in a folder of its own, with no repository",
        ],
    ),
    ("retry", &[RETRY]),
    ("done", &[FINISHED]),
    (
        ISSUE,
        &["Jira answered {} on {}: {}; check the jira connector in /tools"],
    ),
    (
        "shield",
        &[
            "A command changed frozen acceptance tests: {}",
            "Frozen acceptance tests are back as they were: {}.",
        ],
    ),
    ("message", &["A message arrived from session {}"]),
    ("agent", &["The background agent {} ({}) asks:"]),
    ("branch", &["Branch {} from {} in {}"]),
    (
        "undo",
        &[
            "Back to the delivery; {}",
            "Code rewind successful",
            "Left as they are, since the base changed them too: {}",
        ],
    ),
    (
        "pull",
        &[
            "No commits on the branch, so no pull request was opened",
            "No commits on the branch, so there is nothing to review",
        ],
    ),
    ("new", &["Started a new conversation"]),
    (
        "fail",
        &[
            "The merge still has conflicts, so nothing was pushed; {}",
            "The answer hit the output limit and was cut.",
            "The provider refused the answer and nothing of it was kept; {}",
            "The model ended its turn without a word; {}",
            "The work stopped here: {}",
        ],
    ),
];

pub(crate) const RETRY: &str = "{}. Trying again in {}s ({} of {}).";

fn look(words: &str) -> Option<&'static str> {
    let fits = |template: &&str| words::fits(template, words).is_some();
    let before = BEFORE.iter().find(|(_, template)| fits(template));
    if let Some((look, _)) = before {
        return Some(look);
    }
    let found = LOOKS.iter().find(|(_, all)| all.iter().any(fits));
    found.map(|(look, _)| *look)
}

pub(crate) fn marked(about: &str, words: &str) -> Value {
    let mut made = spoken("note", words);
    set(&mut made, ABOUT, string(about));
    made
}

fn recalled(words: &str) -> Option<Value> {
    let mut found = words::fits(SAVED, words)?;
    let fact = found.pop()?;
    let facts = Value::Array(vec![string(fact)]);
    let squad = found.pop()?;
    Some(object(vec![("squad", string(squad)), ("facts", facts)]))
}

pub(super) fn looked(item: &mut Value) {
    if text(item, "kind") != "note" {
        return;
    }
    let words = text(item, "text").to_string();
    if item.get(MEMORY).is_none()
        && let Some(memory) = recalled(&words)
    {
        set(item, MEMORY, memory);
    }
    if text(item, ABOUT).is_empty()
        && let Some(look) = look(&words)
    {
        set(item, ABOUT, string(look));
    }
    match text(item, ABOUT) {
        "done" => set(item, "text", string(FINISHED)),
        ISSUE => {
            let tracker = vec![("name", string(NAME)), ("mark", string(MARK))];
            set(item, "tracker", object(tracker));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
