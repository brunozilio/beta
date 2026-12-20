use crate::door::Door;
use access::{Identity, Principal, Role};
use encoding::sha256::sha256_hex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct One(Arc<AtomicBool>);

impl Identity for One {
    fn identify(&self, credential: &str) -> Option<Principal> {
        (credential == "ana-key" && self.0.load(Ordering::SeqCst)).then(|| Principal {
            id: "ana".to_string(),
            name: "ana".to_string(),
            role: Role::Operator,
        })
    }

    fn mark(&self, credential: &str) -> Option<String> {
        self.identify(credential).map(|_| credential.to_string())
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark)
    }
}

fn door() -> (Door, Arc<AtomicBool>, String) {
    let active = Arc::new(AtomicBool::new(true));
    let door = Door::new(Arc::new(One(Arc::clone(&active))));
    let entry = door.enter("ana-key").unwrap().unwrap();
    (door, active, entry)
}

#[test]
fn a_code_gives_its_own_token_once_and_only_to_who_began() {
    let (door, _, entry) = door();
    let challenge = sha256_hex(b"mine");
    let code = door.grant(&entry, &challenge).unwrap().unwrap();
    assert!(door.taken(&code, "another").unwrap().is_none());
    assert!(door.taken(&code, "mine").unwrap().is_none());
    let code = door.grant(&entry, &challenge).unwrap().unwrap();
    let (token, person) = door.taken(&code, "mine").unwrap().unwrap();
    assert_eq!(person.name, "ana");
    assert_ne!(token, entry);
    assert!(door.taken(&code, "mine").unwrap().is_none());
    door.leave(&entry);
    assert!(door.inside(&token).is_some());
}

#[test]
fn a_token_ends_with_the_access_of_the_person() {
    let (door, active, entry) = door();
    let code = door.grant(&entry, &sha256_hex(b"v")).unwrap().unwrap();
    let (token, _) = door.taken(&code, "v").unwrap().unwrap();
    active.store(false, Ordering::SeqCst);
    assert!(door.inside(&token).is_none());
    assert!(door.grant(&entry, &sha256_hex(b"v")).unwrap().is_none());
}

#[test]
fn nobody_outside_gets_a_code() {
    let (door, _, _) = door();
    assert!(door.grant("made up", &sha256_hex(b"v")).unwrap().is_none());
}
