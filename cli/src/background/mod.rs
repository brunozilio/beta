mod feed;
mod launch;
mod relay;
mod task;

pub use feed::{Fed, Feed};
pub use launch::{CHORE, chore, hooks, option};
pub use relay::{Asker, Relay, answer_from, approval, picked_from, questions, sealed};
pub use task::{Task, task_path};

use sdk::ports::Shell;

pub const DETACHED: &str = "It works on its own in a separate process and cannot ask the person, so any call that needs approval is refused. Its report arrives later as a message from another session, also when this session is waiting; carry on meanwhile, and do not start it again. Stop it with TaskStop and its job id.";

pub const DETACHED_REPORT: &str =
    "A background agent you started has ended. Its report follows; check it before relying on it.";

pub trait Launcher: Send + Sync {
    fn agent(&self, shell: &dyn Shell, task: &str) -> Result<String, String>;
}

pub(crate) fn valid(id: &str) -> bool {
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    !id.is_empty() && id.chars().all(allowed)
}
