pub const CONTEXT_FILE: &str = "Your context, the messages sent to you on each call, is also kept in a file, named in a note on the first message: a JSON object whose \"messages\" list holds one message per line, in the format of the session file. The harness writes it after each step. When the file has changed by your next call, the edited version is what you receive, so you can remove, shorten, summarize or reorganize anything in it with your own tools, such as a long tool output you no longer need. A call left without its result, or a result without its call, is dropped, and the steps taken after the last write follow the edited messages. Reading the whole file brings all of it into your context again, so a targeted change, such as a short script, costs less. The person's own record keeps the whole conversation either way. Trimming material that is no longer relevant keeps your context focused and each call cheaper.";

pub const CONTEXT_PATH: &str = "[{name}] your context file is {file}";

pub const CONTEXT_LOADED: &str =
    "[{name}] loaded your edited context ({before} -> {after} messages)";

pub const CONTEXT_INVALID: &str = "[{name}] your edited context was not loaded: {reason}. The previous context stays, and {file} holds it again.";

pub const CONTEXT_REFUSED: &str = "[{name}] the provider refused your edited context ({reason}); the context from before the edit is back, and {file} holds it again.";

#[cfg(test)]
mod tests {
    use super::{CONTEXT_FILE, CONTEXT_INVALID, CONTEXT_LOADED, CONTEXT_PATH, CONTEXT_REFUSED};

    #[test]
    fn every_context_text_names_the_holes_the_harness_fills() {
        assert!(!CONTEXT_FILE.contains("{file}"));
        assert!(CONTEXT_PATH.contains("{file}"));
        assert!(CONTEXT_LOADED.contains("{before} -> {after}"));
        assert!(CONTEXT_INVALID.contains("{reason}") && CONTEXT_INVALID.contains("{file}"));
        assert!(CONTEXT_REFUSED.contains("{reason}") && CONTEXT_REFUSED.contains("{file}"));
    }
}
