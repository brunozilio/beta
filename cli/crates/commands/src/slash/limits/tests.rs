use super::{FREE, reserved};
use crate::slash::registry;

#[test]
fn a_command_that_reaches_the_whole_server_is_reserved_and_a_skill_is_not() {
    for name in [
        "plugins",
        "config",
        "connect",
        "disconnect",
        "add-dir",
        "watch",
        "lsp",
        "web",
        "resume",
    ] {
        assert!(reserved(name), "{name}");
    }
    assert!(!reserved("provider") && !reserved("commit"));
    let all = registry::all();
    for name in FREE {
        assert!(all.iter().any(|each| each.name() == name), "{name} is gone");
    }
}
