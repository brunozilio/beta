use sdk::ports::Shell;
use std::cell::RefCell;

const LOCAL_ADDRESSES: [&str; 3] = ["localhost:", "127.0.0.1:", "0.0.0.0:"];

pub const UNVERIFIED_SERVER: &str = "Your reply points to a local address, but no background command is running. A server started with bash stops when that call ends. Start it with bash_background, confirm it answers (bash_output, or curl), then reply. If it is not meant to be running, tell the person how to start it instead.";

pub fn finished(shell: &dyn Shell, announced: &RefCell<Vec<String>>) -> Vec<String> {
    let mut announced = announced.borrow_mut();
    let mut notices = Vec::new();
    for job in shell.jobs() {
        let Some(status) = job.exit.filter(|status| *status >= 0) else {
            continue;
        };
        if announced.contains(&job.id) {
            continue;
        }
        announced.push(job.id.clone());
        notices.push(format!(
            "Background command {} ({}) exited with status {status}. Read its output with bash_output if needed.",
            job.id, job.command
        ));
    }
    notices
}

pub fn unverified(shell: &dyn Shell, reply: &str) -> bool {
    let local = LOCAL_ADDRESSES
        .iter()
        .any(|address| reply.contains(address));
    local && !shell.jobs().iter().any(|job| job.exit.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::Memory;

    #[test]
    fn a_command_that_ended_by_itself_is_announced_once() {
        let shell = Memory::default();
        let id = shell.start("npm test -- --watch", "/work").unwrap();
        let announced = RefCell::new(Vec::new());
        assert!(finished(&shell, &announced).is_empty());
        shell.end(&id, 1);
        let notices = finished(&shell, &announced);
        assert_eq!(
            notices,
            vec![
                "Background command bg_1 (npm test -- --watch) exited with status 1. Read its output with bash_output if needed."
            ]
        );
        assert!(finished(&shell, &announced).is_empty());
    }

    #[test]
    fn a_command_that_was_stopped_is_not_announced() {
        let shell = Memory::default();
        let id = shell.start("npm start", "/work").unwrap();
        shell.stop(&id).unwrap();
        assert!(finished(&shell, &RefCell::new(Vec::new())).is_empty());
    }

    #[test]
    fn a_local_address_without_a_running_command_is_unverified() {
        let shell = Memory::default();
        let reply = "The app is up at http://localhost:3000";
        assert!(unverified(&shell, reply));
        let id = shell.start("npm start", "/work").unwrap();
        assert!(!unverified(&shell, reply));
        assert!(!unverified(&shell, "The tests pass."));
        shell.end(&id, 0);
        assert!(unverified(&shell, "Open 127.0.0.1:8080"));
    }
}
