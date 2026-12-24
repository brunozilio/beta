mod hooks;
mod running;
mod scheduler;

use access::{Principal, Role};
use builtin::watches::Shelf;
use remote::audit::By;
use sdk::ports::Files;

pub use hooks::events;
pub use running::running;
pub use scheduler::start;

pub fn active(files: &dyn Files, home: &str) -> bool {
    let shelf = Shelf { files, home };
    shelf.all().0.iter().any(|watch| !watch.paused) || crate::flows::waiting(files, home)
}

pub fn by(watch: &str) -> By {
    let name = format!("watch {watch}");
    By {
        who: Principal {
            id: name.clone(),
            name,
            role: Role::Owner,
        },
        via: "watch",
    }
}
