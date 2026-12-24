use super::fields::{Field, Kind, TASK, may, must, query};
use super::{Action, Effect, Group, apart, tool};
use crate::card::{COLUMNS, EFFORTS};

const READS: (Group, Effect) = (Group::See, Effect::Reads);
const WORKS: (Group, Effect) = (Group::Work, Effect::Changes);
const CLEARS: (Group, Effect) = (Group::Work, Effect::Destroys);
const PRIORITIES: Kind = Kind::Pick(&crate::assigning::PRIORITIES);
const TYPES: Kind = Kind::Pick(&crate::assigning::TYPES);
const MODES: Kind = Kind::Pick(&["default", "accept_edits", "bypass"]);
const EFFORT: Field = may("effort", Kind::Pick(&EFFORTS), "How hard the model thinks");
const MODEL: Field = may("model", Kind::Text, "Another model from get_options");
const MODE: Field = may(
    "buildMode",
    MODES,
    "What the agent may do alone while it builds: ask first, edit files, or everything",
);
const WORKER: Field = may(
    "worker",
    Kind::Text,
    "Where its commands run: auto, server or a worker's id from list_workers",
);
const STOP: Field = may(
    "stop",
    Kind::Flag,
    "Stop the agent first when it is working",
);
const AGENT: Field = must(
    "agent",
    Kind::Text,
    "The subagent's id, as the task shows it",
);
const JOB: Field = must(
    "job",
    Kind::Text,
    "The background command's id, as the task shows it",
);

pub const ALL: &[Action] = &[
    tool(
        "POST /api/cards",
        "create_task",
        WORKS,
        "Create a task on the board. With start, the agent begins planning it at once.",
        &[
            must("description", Kind::Text, "What has to be done, in full"),
            may(
                "title",
                Kind::Text,
                "A short title; written from the description when missing",
            ),
            may("project", Kind::Text, "The squad's id, from list_squads"),
            must("model", Kind::Text, "A model from get_options"),
            may("start", Kind::Flag, "Start working on it now"),
            EFFORT,
            MODE,
            WORKER,
        ],
    ),
    tool(
        "PATCH /api/cards/:id",
        "update_task",
        WORKS,
        "Change a task's title, priority, type, model, effort, build mode or worker.",
        &[
            TASK,
            may("title", Kind::Text, "The new title"),
            may("priority", PRIORITIES, "The new priority"),
            may("taskType", TYPES, "The new type of the task"),
            MODEL,
            EFFORT,
            MODE,
            WORKER,
        ],
    ),
    tool(
        "DELETE /api/cards/:id",
        "delete_task",
        CLEARS,
        "Delete a task with its conversation and its working copy. This cannot be undone.",
        &[TASK, STOP],
    ),
    tool(
        "POST /api/cards/:id/start",
        "start_task",
        WORKS,
        "Start a task, or carry on one that stopped.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/message",
        "send_message",
        WORKS,
        "Send a message to a task's agent. It is queued while the agent works.",
        &[TASK, must("text", Kind::Text, "The message"), EFFORT],
    ),
    tool(
        "POST /api/cards/:id/stop",
        "stop_task",
        WORKS,
        "Stop what a task's agent is doing now. The task stays where it is.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/front",
        "move_task_to_front",
        WORKS,
        "Move a task that waits in the queue to the front of it.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/move",
        "move_task",
        WORKS,
        "Move a task to another column of the board.",
        &[
            TASK,
            must("column", Kind::Pick(&COLUMNS), "The column to move it to"),
            STOP,
        ],
    ),
    tool(
        "PUT /api/cards/:id/brief",
        "set_brief",
        WORKS,
        "Write a task's problem and acceptance criteria, replacing the ones it has.",
        &[
            TASK,
            must("problem", Kind::Text, "The problem, up to 2000 characters"),
            must(
                "criteria",
                Kind::Shape(
                    r#"{"type":"array","maxItems":20,"items":{"type":"object","properties":{"text":{"type":"string"},"done":{"type":"boolean"}},"required":["text"]}}"#,
                ),
                "The acceptance criteria",
            ),
        ],
    ),
    tool(
        "POST /api/cards/:id/probe",
        "check_task_folder",
        WORKS,
        "Check that a task can write files and run commands in its folder.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/fix",
        "fix_pull_request",
        WORKS,
        "Have the agent resolve a pull request's conflict or repair its failing checks.",
        &[
            TASK,
            must("what", Kind::Pick(&["conflict", "checks"]), "What to fix"),
        ],
    ),
    tool(
        "POST /api/cards/:id/owner",
        "take_task",
        WORKS,
        "Take over another person's task, as an administrator; it is yours from then on.",
        &[TASK],
    ),
    tool(
        "POST /api/cards/:id/queued",
        "send_queued_message",
        WORKS,
        "Send a queued message now, interrupting the agent.",
        &[TASK, must("item", Kind::Text, "The queued message's id")],
    ),
    tool(
        "DELETE /api/cards/:id/queued",
        "remove_queued_message",
        CLEARS,
        "Remove a message that is still queued.",
        &[TASK, must("item", Kind::Text, "The queued message's id")],
    ),
    tool(
        "GET /api/cards/:id/rewind",
        "preview_rewind",
        READS,
        "List the files that going back to a message would change.",
        &[
            TASK,
            Field {
                needed: true,
                ..query("item", Kind::Text, "The message's id")
            },
        ],
    ),
    tool(
        "POST /api/cards/:id/rewind",
        "rewind_task",
        CLEARS,
        "Take a task's files and conversation back to before a message.",
        &[TASK, must("item", Kind::Text, "The message's id")],
    ),
    tool(
        "GET /api/cards/:id/files",
        "find_task_files",
        READS,
        "Find files of a task's working copy by name, eight at most.",
        &[TASK, query("q", Kind::Text, "Part of the path")],
    ),
    tool(
        "GET /api/cards/:id/job",
        "read_background_command",
        READS,
        "Read a piece of a background command's log, 64 KB at most.",
        &[
            TASK,
            Field {
                needed: true,
                ..query("job", Kind::Text, "The background command's id")
            },
            query(
                "from",
                Kind::Whole,
                "Where in the log to start; the end when missing",
            ),
        ],
    ),
    tool(
        "DELETE /api/cards/:id/job",
        "stop_background_command",
        CLEARS,
        "Stop a background command of a task.",
        &[TASK, JOB],
    ),
    tool(
        "GET /api/cards/:id/agent",
        "read_subagent",
        READS,
        "Read what a subagent of a task did.",
        &[
            TASK,
            Field {
                needed: true,
                ..query("agent", Kind::Text, "The subagent's id")
            },
            query("from", Kind::Whole, "The first item to read"),
        ],
    ),
    tool(
        "POST /api/cards/:id/agent",
        "message_subagent",
        WORKS,
        "Send a message to a subagent that is running.",
        &[TASK, AGENT, must("text", Kind::Text, "The message")],
    ),
    tool(
        "DELETE /api/cards/:id/agent",
        "stop_subagent",
        CLEARS,
        "Stop a subagent that is running.",
        &[TASK, AGENT],
    ),
    apart(
        "POST /api/cards/:id/dialog",
        "a dialog may ask for a password or a token, which never goes through another AI",
    ),
    apart(
        "GET /api/connections",
        "it names the server's own accounts for the page; get_options reads what a task needs",
    ),
    apart(
        "GET /api/search",
        "it searches for the page; list_tasks finds tasks by their words",
    ),
    apart(
        "GET /api/state",
        "it is the whole board at once; list_tasks, get_task, list_squads and get_options read it in parts",
    ),
];
