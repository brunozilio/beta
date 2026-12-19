use super::Door;
use access::{Identity, Principal, Role};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct One {
    open: AtomicBool,
}

impl Identity for One {
    fn identify(&self, credential: &str) -> Option<Principal> {
        let known = credential == "ana-key" && self.open.load(Ordering::SeqCst);
        known.then(|| Principal {
            id: "ana".to_string(),
            name: "ana".to_string(),
            role: Role::Viewer,
        })
    }
}

fn door() -> (Door, Arc<One>) {
    let one = Arc::new(One {
        open: AtomicBool::new(true),
    });
    (Door::new(one.clone()), one)
}

#[test]
fn a_key_opens_an_entry_that_ends_when_the_access_is_taken_back() {
    let (door, one) = door();
    assert_eq!(door.enter("wrong"), Ok(None));
    let entry = door.enter("ana-key").unwrap().unwrap();
    assert!(!entry.contains("ana-key"));
    assert_eq!(door.inside(&entry).unwrap().role, Role::Viewer);
    one.open.store(false, Ordering::SeqCst);
    assert_eq!(door.inside(&entry), None);
    one.open.store(true, Ordering::SeqCst);
    assert_eq!(door.inside(&entry), None);
}

#[test]
fn a_code_enters_once_and_a_pass_is_taken_once() {
    let (door, _) = door();
    let code = door.code(Principal::owner()).unwrap();
    let entry = door.enter(&code).unwrap().unwrap();
    assert_eq!(door.enter(&code), Ok(None));
    assert_eq!(door.inside(&entry), Some(Principal::owner()));
    let pass = door.pass(Principal::owner()).unwrap();
    assert_eq!(door.inside(&pass), None);
    assert_eq!(door.identify(&pass), Some(Principal::owner()));
    assert_eq!(door.identify(&pass), None);
    door.leave(&entry);
    assert_eq!(door.inside(&entry), None);
}

#[test]
fn someone_the_company_disabled_is_out_at_the_next_request() {
    let (door, _) = door();
    let standing = Arc::new(AtomicBool::new(true));
    let still = Arc::clone(&standing);
    let door = door.standing(Arc::new(move |_| still.load(Ordering::SeqCst)));
    let entry = door
        .admit(access::Admitted {
            principal: Principal::owner(),
            lasts: std::time::Duration::from_secs(60),
        })
        .unwrap();
    assert!(door.inside(&entry).is_some());
    standing.store(false, Ordering::SeqCst);
    assert!(door.inside(&entry).is_none());
}
