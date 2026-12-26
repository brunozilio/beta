use super::fields::{Field, Kind, TASK, may, must, query};
use super::{Action, Effect, Group, apart, tool};
use crate::merging::METHODS;
use crate::threads::KINDS;

const READS: (Group, Effect) = (Group::See, Effect::Reads);
const APPROVES: (Group, Effect) = (Group::Approve, Effect::Changes);
const FINAL: (Group, Effect) = (Group::Approve, Effect::Destroys);
const THREAD: Field = must("thread", Kind::Text, "The review thread's id");
const COMMENT: Field = must("comment", Kind::Text, "The comment's id");
const WORDS: Field = must("text", Kind::Text, "The comment, up to 4000 characters");
const SIDES: Kind = Kind::Pick(&["old", "new"]);
const COMMENTS: Field = may(
    "comments",
    Kind::Shape(
        r#"{"type":"array","maxItems":40,"items":{"type":"object","properties":{"quote":{"type":"string"},"text":{"type":"string"}},"required":["quote","text"]}}"#,
    ),
    "Comments on quoted parts of the plan",
);

pub const ALL: &[Action] = &[
    tool(
        "POST /api/cards/:id/plan",
        "decide_plan",
        APPROVES,
        "Accept a task's plan, send it back with feedback, or put it aside.",
        &[
            TASK,
            must(
                "choice",
                Kind::Pick(&["accept", "auto", "manual", "keep", "dismiss", "return"]),
                "accept builds with file edits allowed, auto builds without asking, manual asks for each edit, keep goes on planning, dismiss puts the plan aside, return sends the task back to planning",
            ),
            may("feedback", Kind::Text, "What to change, with keep"),
            COMMENTS,
        ],
    ),
    tool(
        "POST /api/cards/:id/answer",
        "answer_agent",
        APPROVES,
        "Answer what a task's agent is waiting for: a permission, a question or a plan review.",
        &[
            TASK,
            must(
                "asked",
                Kind::Whole,
                "The number of the question, from get_task",
            ),
            may(
                "item",
                Kind::Text,
                "The id of the request you read there; needed for a permission and once its number was used before",
            ),
            may(
                "choice",
                Kind::Pick(&["yes", "always", "rule", "instead", "no"]),
                "For a permission; instead needs a text",
            ),
            may(
                "text",
                Kind::Text,
                "What to do instead, or what to change in the plan",
            ),
            may(
                "answers",
                Kind::Shape(
                    r#"{"type":"array","items":{"type":"array","items":{"type":"string"}}}"#,
                ),
                "For questions: the picks of each question, in order",
            ),
            may(
                "dismiss",
                Kind::Flag,
                "Leave the questions without an answer",
            ),
            may(
                "verdict",
                Kind::Pick(&["accept", "bypass", "manual", "change", "dismiss"]),
                "For a plan review",
            ),
            COMMENTS,
        ],
    ),
    tool(
        "POST /api/cards/:id/drawing",
        "pick_in_drawing",
        APPROVES,
        "Pick an option of the screen a task's agent drew while planning. The last pick answers it.",
        &[
            TASK,
            must(
                "item",
                Kind::Text,
                "The id of the DrawScreen or Prototype item, from get_task",
            ),
            must(
                "decision",
                Kind::Whole,
                "The decision's place in it, from 0",
            ),
            must(
                "option",
                Kind::Whole,
                "The option's place in that decision, from 0",
            ),
        ],
    ),
    tool(
        "GET /api/cards/:id/drawing",
        "get_drawing",
        READS,
        "Read the HTML of a screen a task's agent drew while planning.",
        &[
            TASK,
            query(
                "name",
                Kind::Text,
                "The drawing named in the item, from get_task",
            ),
        ],
    ),
    tool(
        "POST /api/cards/:id/deliver",
        "open_pull_request",
        APPROVES,
        "Push a task's changes and open its pull request.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/merge",
        "merge_task",
        FINAL,
        "Merge every open pull request of a task. This cannot be undone here.",
        &[TASK, must("method", Kind::Pick(&METHODS), "How to merge")],
    ),
    tool(
        "POST /api/cards/:id/close",
        "close_empty_pull_request",
        APPROVES,
        "Close a task's open pull requests that no longer change anything and finish the task.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/reviewed",
        "finish_review",
        APPROVES,
        "Mark a task's changes as reviewed, or take the mark back.",
        &[
            TASK,
            must(
                "print",
                Kind::Text,
                "The print of the changes, from get_diff",
            ),
            must("on", Kind::Flag, "True to mark, false to take it back"),
        ],
    ),
    tool(
        "GET /api/cards/:id/diff",
        "get_diff",
        READS,
        "Read a task's changes as a diff, a page at a time.",
        &[TASK],
    ),
    apart(
        "GET /api/cards/:id/map",
        "the page draws the clusters with it while the changes load, and get_diff names every changed file",
    ),
    tool(
        "GET /api/cards/:id/lines",
        "read_changed_file",
        READS,
        "Read lines of a file among a task's changes, 400 at most.",
        &[
            TASK,
            Field {
                needed: true,
                ..query("path", Kind::Text, "The file's path")
            },
            query("from", Kind::Whole, "The first line, counted from 1"),
            query("count", Kind::Whole, "How many lines; 20 when missing"),
            query("side", SIDES, "The file before or after the changes"),
        ],
    ),
    tool(
        "POST /api/cards/:id/threads",
        "comment_on_line",
        APPROVES,
        "Open a review thread on a changed line.",
        &[
            TASK,
            must("path", Kind::Text, "The file's path"),
            must("side", SIDES, "old for a removed line, new for the others"),
            must("line", Kind::Whole, "The line's number"),
            WORDS,
        ],
    ),
    tool(
        "POST /api/cards/:id/comments",
        "reply_to_thread",
        APPROVES,
        "Reply in a review thread.",
        &[TASK, THREAD, WORDS],
    ),
    tool(
        "PATCH /api/cards/:id/comments",
        "edit_comment",
        APPROVES,
        "Edit one of your own review comments.",
        &[TASK, THREAD, COMMENT, WORDS],
    ),
    tool(
        "DELETE /api/cards/:id/comments",
        "delete_comment",
        FINAL,
        "Delete one of your own review comments.",
        &[TASK, THREAD, COMMENT],
    ),
    tool(
        "POST /api/cards/:id/reactions",
        "react_to_comment",
        APPROVES,
        "Add or remove your reaction to a review comment.",
        &[
            TASK,
            THREAD,
            COMMENT,
            must("kind", Kind::Pick(&KINDS), "The reaction"),
        ],
    ),
    tool(
        "POST /api/cards/:id/resolve",
        "resolve_thread",
        APPROVES,
        "Resolve a review thread, or open it again.",
        &[
            TASK,
            THREAD,
            may("resolved", Kind::Flag, "False to open it again"),
        ],
    ),
    tool(
        "POST /api/cards/:id/notes",
        "send_review",
        (Group::Work, Effect::Changes),
        "Send the agent the open review threads it has not seen.",
        &[
            TASK,
            may(
                "requested",
                Kind::Flag,
                "Send them as a request for changes",
            ),
        ],
    ),
    tool(
        "POST /api/cards/:id/opinion",
        "ask_second_opinion",
        (Group::Work, Effect::Changes),
        "Have another model review a task's changes.",
        &[
            TASK,
            may("model", Kind::Text, "One of the readers from get_diff"),
        ],
    ),
    tool(
        "DELETE /api/cards/:id/opinion",
        "stop_second_opinion",
        (Group::Work, Effect::Destroys),
        "Stop a review another model is doing.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/finding",
        "settle_finding",
        (Group::Work, Effect::Changes),
        "Send a finding of the second opinion to the agent, or all of them, answer one on its line, ignore one or bring it back.",
        &[
            TASK,
            may(
                "finding",
                Kind::Text,
                "The finding's id; not needed with fixall",
            ),
            must(
                "act",
                Kind::Pick(&["fix", "fixall", "reply", "ignore", "restore"]),
                "What to do with it",
            ),
            may("text", Kind::Text, "What to answer, with reply"),
        ],
    ),
];
