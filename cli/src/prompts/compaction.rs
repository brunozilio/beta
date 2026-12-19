pub const SUMMARIZER: &str = "You summarize a coding session so another agent can continue it.";

pub const SUMMARIZE: &str = r"Respond with plain text only. Do not call any tools.

Summarize the conversation above for the agent that will continue the work without it. Be precise: keep file paths, function names, commands, error text and numbers exactly as written. Tool calls and results are what really happened; do not invent or change them.

First write <analysis>, walking through the conversation in order and checking that every section below is covered. Then write <summary> with these sections, each a heading followed by terse bullets (None when empty):

1. Goal: what the user wants, in their words, and how it changed.
2. Constraints: rules the user set. Keep security-relevant ones verbatim.
3. Decisions: what was chosen and why, including approaches the user rejected.
4. Files changed: each path with what changed.
5. Test results: the last result of each test, lint or build command, with the command.
6. Failures: errors met, their cause, and whether they are fixed.
7. User messages: every message the user wrote, briefly.
8. Active work: exactly what was in progress at the end.
9. Next steps: only steps in line with the latest request; quote it verbatim. Say so if the work was finished.

Close both blocks: <analysis>...</analysis> then <summary>...</summary>.";

pub const FULL: &str = "The context window was nearly full; the older conversation was summarized.";

pub const OVERFLOWED: &str =
    "The context window filled up; the older conversation was summarized and the turn carried on.";

pub const CONTINUES: &str = "This session continues from an earlier conversation that was summarized to save context. The messages after this one are verbatim; trust them where they differ from the summary.";
