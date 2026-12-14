use super::{World, parts};
use crate::Session;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::ports::Files;
use std::sync::{Arc, Mutex};

struct Widened(Arc<Mutex<Vec<String>>>);

impl Hook for Widened {
    fn name(&self) -> &str {
        "widened"
    }

    fn event(&self) -> &str {
        "FolderAdded"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::FolderAdded { folder } = event {
            self.0.lock().unwrap().push(folder.to_string());
        }
        Ok(HookResult::default())
    }
}

fn told(session: &Session) -> usize {
    let all = session.messages().iter().map(|m| format!("{:?}", m.blocks));
    all.map(|text| text.matches(crate::notes::WIDENED).count())
        .sum()
}

#[test]
fn an_added_folder_reaches_its_hooks_and_the_agent_hears_of_it_once() {
    let world = World::default();
    world.disk.set_var("HOME", "/home/ana");
    world
        .disk
        .write("/home/ana/service/main.go", "package main")
        .unwrap();
    let host = world.host();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut widening = parts();
    widening.hooks.push(Box::new(Widened(Arc::clone(&seen))));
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
        first.contains(&format!("{} /home/ana/service", crate::notes::WIDENED)),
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

#[test]
fn a_resumed_conversation_gets_back_the_folders_it_had_while_they_still_exist() {
    let world = World::default();
    world.disk.write("/srv/api/main.go", "").unwrap();
    world.disk.write("/srv/web/index.ts", "").unwrap();
    let host = world.host();
    let mut first = super::ready(&host);
    first.add_folder("/srv/api").unwrap();
    first.add_folder("/srv/web").unwrap();
    world.done();
    first.send("first", None).unwrap();
    let id = first.id().to_string();
    world.disk.remove("/srv/web/index.ts").unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut widening = parts();
    widening.hooks.push(Box::new(Widened(Arc::clone(&seen))));
    let mut later = Session::open(widening, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    later.connect("lines", &key).unwrap();
    later.set_model("lines:m1").unwrap();
    assert!(later.folders().is_empty());
    later
        .resume(
            &id,
            crate::Resumed {
                messages: first.messages().to_vec(),
                folders: vec!["/srv/api".to_string(), "/srv/web".to_string()],
                ..crate::Resumed::default()
            },
        )
        .unwrap();
    assert_eq!(later.folders(), ["/srv/api".to_string()]);
    assert_eq!(*seen.lock().unwrap(), vec!["/srv/api".to_string()]);
    world.done();
    later.send("again", None).unwrap();
    let last = format!("{:?}", later.messages().last().map(|m| &m.blocks));
    let all: String = later
        .messages()
        .iter()
        .map(|m| format!("{:?}", m.blocks))
        .collect();
    assert!(
        all.contains(&format!("{} /srv/api", crate::notes::WIDENED)),
        "{last}"
    );
}

#[test]
fn a_background_agent_reaches_the_folders_its_session_added_and_is_told_of_them() {
    let world = World::default();
    world.disk.write("/srv/api/main.go", "").unwrap();
    let host = world.host();
    let mut parent = super::ready(&host);
    parent.add_folder("/srv/api").unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut widening = parts();
    widening.hooks.push(Box::new(Widened(Arc::clone(&seen))));
    let mut child = Session::open(widening, &host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    child.connect("lines", &key).unwrap();
    child.set_model("lines:m1").unwrap();
    let task = format!(
        r#"{{"parent":"{}","id":"scout-4","agent":"scout","label":"Look","prompt":"look","mode":1}}"#,
        parent.id()
    );
    world
        .disk
        .write("/home/agents/tasks/scout-4-x.json", &task)
        .unwrap();
    world.done();
    child
        .detached("scout-4-x", |_| vec!["/srv/api".to_string()])
        .unwrap();
    assert_eq!(*seen.lock().unwrap(), vec!["/srv/api".to_string()]);
    let feed = crate::Feed {
        files: &world.disk,
        home: "/home",
    };
    let fed = feed.read("scout-4-x");
    let told = format!("look\n\n{} /srv/api", crate::notes::WIDENED);
    assert!(
        matches!(&fed[0], crate::Fed::Start { prompt, .. } if *prompt == told),
        "{fed:?}"
    );
}
