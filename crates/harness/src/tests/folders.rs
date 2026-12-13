use super::{World, parts};
use crate::Session;
use sdk::ports::Files;
use sdk::{Attempt, Guardrail, Past};
use std::sync::{Arc, Mutex};
use testkit::PROMPTS;

struct Widened(Arc<Mutex<Vec<String>>>);

impl Guardrail for Widened {
    fn name(&self) -> &'static str {
        "widened"
    }

    fn check(&self, _attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        Ok(())
    }

    fn widen(&self, folder: &str, _files: &dyn Files) {
        self.0.lock().unwrap().push(folder.to_string());
    }
}

fn told(session: &Session) -> usize {
    let all = session.messages().iter().map(|m| format!("{:?}", m.blocks));
    all.map(|text| text.matches(PROMPTS.widened).count()).sum()
}

#[test]
fn an_added_folder_reaches_every_guardrail_and_the_agent_hears_of_it_once() {
    let world = World::default();
    world.disk.set_var("HOME", "/home/ana");
    world
        .disk
        .write("/home/ana/service/main.go", "package main")
        .unwrap();
    let host = world.host();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut widening = parts();
    widening
        .guardrails
        .push(Box::new(Widened(Arc::clone(&seen))));
    let mut session = Session::open(widening, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    session.connect("lines", &key).unwrap();
    session.set_model("lines:m1").unwrap();
    let added = session.add_folder("~/service").unwrap();
    assert_eq!(added, "/home/ana/service");
    assert_eq!(*seen.lock().unwrap(), vec!["/home/ana/service".to_string()]);
    assert_eq!(session.folders(), ["/home/ana/service".to_string()]);
    world.done();
    world.done();
    session.send("first", None).unwrap();
    let first = format!("{:?}", session.messages()[0].blocks);
    assert!(
        first.contains(&format!("{} /home/ana/service", PROMPTS.widened)),
        "{first}"
    );
    session.send("second", None).unwrap();
    assert_eq!(told(&session), 1);
}

#[test]
fn a_cleared_conversation_is_told_again_which_folders_were_added() {
    let world = World::default();
    world
        .disk
        .write("/srv/api/main.go", "package main")
        .unwrap();
    let host = world.host();
    let mut session = super::ready(&host);
    session.add_folder("/srv/api").unwrap();
    world.done();
    world.done();
    session.send("first", None).unwrap();
    session.clear();
    session.send("again", None).unwrap();
    assert_eq!(told(&session), 1);
}

#[test]
fn a_folder_that_is_missing_already_inside_or_unnamed_is_refused_with_what_to_do() {
    let world = World::default();
    world.disk.write("/work/src/lib.rs", "").unwrap();
    world.disk.write("/srv/api/main.go", "").unwrap();
    let host = world.host();
    let mut session = super::ready(&host);
    let missing = session.add_folder("/nowhere").unwrap_err();
    assert!(missing.contains("name a folder that exists"), "{missing}");
    let inside = session.add_folder("src").unwrap_err();
    assert!(
        inside.contains("already inside the workspace /work"),
        "{inside}"
    );
    let empty = session.add_folder("  ").unwrap_err();
    assert!(empty.contains("/add-dir <folder>"), "{empty}");
    session.add_folder("/srv/api").unwrap();
    let twice = session.add_folder("/srv/api").unwrap_err();
    assert!(twice.contains("already part of the workspace"), "{twice}");
    assert_eq!(session.folders().len(), 1);
}
