//! What the desktop app knows without drawing: the session thread, the
//! `Front` and `Console` it hands the engine, and the transcript it keeps.
//! A future web screen can reuse all of it.

pub mod console;
pub mod draft;
pub mod flow;
pub mod front;
pub mod git;
pub mod ime;
pub mod replay;
pub mod selection;
pub mod session;
pub mod shown;
pub mod tab;
pub mod transcript;

pub use front::{DesktopFront, Pending, Update};
pub use sdk::front::{Answer, Task, Verdict};
pub use session::Handle;
pub use shown::{Asked, Shown};
pub use transcript::{Agent, Call, Item, Transcript};
