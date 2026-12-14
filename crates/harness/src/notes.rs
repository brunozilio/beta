pub const FORKED: &str = "The conversation continues in a fork from here.";

pub const READ_ONLY: &str =
    "this agent only reads; report what should change instead of changing it";

pub const HEARD: &str = "The person wrote to you while you worked. Their words follow; take them into account and carry on with your task.";

pub const DETACHED: &str = "It works on its own in a separate process and cannot ask the person, so any call that needs approval is refused. Its report arrives later as a message from another session, also when this session is waiting; carry on meanwhile, and do not start it again. Stop it with TaskStop and its job id.";

pub const DETACHED_REPORT: &str =
    "A background agent you started has ended. Its report follows; check it before relying on it.";
