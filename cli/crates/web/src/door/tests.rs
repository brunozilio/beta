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

    fn mark(&self, credential: &str) -> Option<String> {
        self.identify(credential)
            .map(|_| format!("mark of {credential}"))
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        self.identify(mark.strip_prefix("mark of ")?)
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
fn a_code_enters_once() {
    let (door, _) = door();
    let code = door.code(Principal::owner()).unwrap();
    let entry = door.redeem(&code).unwrap().unwrap();
    assert_eq!(door.redeem(&code), Ok(None));
    assert_eq!(door.inside(&entry), Some(Principal::owner()));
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

#[derive(Default)]
struct Paper(std::sync::Mutex<Option<json::Value>>);

impl access::Ledger for Paper {
    fn read(&self) -> json::Value {
        self.0.lock().unwrap().clone().unwrap_or(json::Value::Null)
    }

    fn write(&self, entries: &json::Value) {
        *self.0.lock().unwrap() = Some(entries.clone());
    }
}

#[test]
fn whoever_was_inside_stays_inside_after_a_restart_until_they_leave_or_lose_access() {
    let paper = Arc::new(Paper::default());
    let restarted = || {
        let (door, one) = door();
        (door.remembering(paper.clone()), one)
    };
    let (first, _) = restarted();
    let ana = first.enter("ana-key").unwrap().unwrap();
    let owner = first
        .redeem(&first.code(Principal::owner()).unwrap())
        .unwrap()
        .unwrap();
    let code = first.code(Principal::owner()).unwrap();
    let (second, one) = restarted();
    assert_eq!(second.inside(&ana).unwrap().name, "ana");
    assert_eq!(second.inside(&owner), Some(Principal::owner()));
    assert_eq!(second.redeem(&code), Ok(None));
    second.leave(&owner);
    one.open.store(false, Ordering::SeqCst);
    assert_eq!(second.inside(&ana), None);
    let (third, _) = restarted();
    assert_eq!((third.inside(&ana), third.inside(&owner)), (None, None));
}

#[test]
fn what_is_kept_is_neither_the_entry_nor_the_key_and_an_old_one_is_dropped() {
    let paper = Arc::new(Paper::default());
    let (first, _) = door();
    let first = first.remembering(paper.clone());
    let ana = first.enter("ana-key").unwrap().unwrap();
    let kept = access::Ledger::read(&*paper).to_json();
    assert!(!kept.contains(&ana) && !kept.contains("\"ana-key\""));
    let (again, _) = door();
    let digest = kept.split("\"entry\":\"").nth(1).unwrap();
    let digest = digest.split('"').next().unwrap();
    assert_eq!(again.remembering(paper.clone()).inside(digest), None);
    let until = kept.split("\"until\":").nth(1).unwrap();
    let until: String = until.chars().take_while(char::is_ascii_digit).collect();
    let old = json::parse(&kept.replace(&until, "1000")).unwrap();
    access::Ledger::write(&*paper, &old);
    let (late, _) = door();
    assert_eq!(late.remembering(paper).inside(&ana), None);
}

fn someone(n: usize) -> access::Admitted {
    access::Admitted {
        principal: Principal {
            id: format!("sso:{n}"),
            name: format!("person {n}"),
            role: Role::Viewer,
        },
        lasts: std::time::Duration::from_secs(600),
    }
}

#[test]
fn one_person_signing_in_again_and_again_keeps_only_their_newest_entries_and_blocks_nobody() {
    let (door, _) = door();
    let first = door.enter("ana-key").unwrap().unwrap();
    let mut last = first.clone();
    for _ in 0..1_100 {
        last = door.enter("ana-key").unwrap().unwrap();
    }
    assert_eq!(door.inside(&first), None);
    assert_eq!(door.inside(&last).unwrap().name, "ana");
    let owner = door.redeem(&door.code(Principal::owner()).unwrap());
    assert!(door.inside(&owner.unwrap().unwrap()).is_some());
    assert!(door.admit(someone(1)).is_ok());
}

#[test]
fn a_code_that_found_no_room_still_works_once_there_is_some() {
    let (door, _) = door();
    let entries: Vec<String> = (0..1_000)
        .map(|n| door.admit(someone(n)).unwrap())
        .collect();
    let code = door.code(Principal::owner()).unwrap();
    assert!(door.redeem(&code).is_err());
    door.leave(&entries[0]);
    let entry = door.redeem(&code).unwrap().unwrap();
    assert_eq!(door.inside(&entry), Some(Principal::owner()));
    assert_eq!(door.redeem(&code), Ok(None));
}

#[test]
fn a_person_over_their_entries_loses_only_the_oldest_even_when_all_were_made_in_one_second() {
    let (door, _) = door();
    let made: Vec<String> = (0..11)
        .map(|_| door.enter("ana-key").unwrap().unwrap())
        .collect();
    assert_eq!(door.inside(&made[0]), None);
    for entry in &made[1..] {
        assert_eq!(door.inside(entry).unwrap().name, "ana");
    }
}
