use super::fields::{Field, Kind, must};
use super::{Action, Effect, Group, tool};

const READS: (Group, Effect) = (Group::Manage, Effect::Reads);
const SETS: (Group, Effect) = (Group::Manage, Effect::Changes);
const ENDS: (Group, Effect) = (Group::Manage, Effect::Destroys);
const WORKER: Field = must("worker", Kind::Text, "The id, from list_workers, or server");

pub const ALL: &[Action] = &[
    tool(
        "GET /api/server/workers",
        "list_workers",
        READS,
        "List the central server and the workers, with what each has, how busy it is and how many tasks it takes at the same time.",
        &[],
    ),
    tool(
        "PUT /api/server/workers",
        "set_worker_limit",
        SETS,
        "Change how many tasks a worker, or the central server, takes at the same time, whatever their stage.",
        &[WORKER, must("limit", Kind::Whole, "From 1 to 8")],
    ),
    tool(
        "DELETE /api/server/workers",
        "disconnect_worker",
        ENDS,
        "Disconnect a worker. Its tasks go on on another one.",
        &[WORKER],
    ),
    tool(
        "PUT /api/server/queue",
        "pause_queue",
        SETS,
        "Pause or resume the queue of one stage: while paused nothing new starts in it, what runs goes on and the other stages are left alone.",
        &[
            must(
                "lane",
                Kind::Pick(&["planning", "working", "review"]),
                "Which stage",
            ),
            must("paused", Kind::Flag, "Whether it is paused"),
        ],
    ),
];
