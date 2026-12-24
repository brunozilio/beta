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
        "Change how many tasks a worker, or the central server, builds at the same time.",
        &[WORKER, must("limit", Kind::Whole, "From 1 to 8")],
    ),
    tool(
        "DELETE /api/server/workers",
        "disconnect_worker",
        ENDS,
        "Disconnect a worker. Its tasks go on on another one.",
        &[WORKER],
    ),
];
