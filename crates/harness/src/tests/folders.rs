use super::{World, parts};
use crate::Session;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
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

fn widening<'a>(host: &'a crate::Host<'a>, seen: &Arc<Mutex<Vec<String>>>) -> Session<'a> {
    let mut widening = parts();
    widening.hooks.push(Box::new(Widened(Arc::clone(seen))));
    let mut session = Session::open(widening, host).unwrap();
    crate::tests::keyed();
    session.set_model("lines:m1").unwrap();
    session
}

#[test]
fn an_added_folder_reaches_its_hooks_once_and_is_kept_by_the_session() {
    let world = World::default();
    let host = world.host();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut session = widening(&host, &seen);
    assert!(session.add_folder("/srv/api"));
    assert!(!session.add_folder("/srv/api"));
    assert_eq!(*seen.lock().unwrap(), vec!["/srv/api".to_string()]);
    assert_eq!(session.folders(), ["/srv/api".to_string()]);
    session.clear();
    assert_eq!(session.folders(), ["/srv/api".to_string()]);
}

#[test]
fn a_resumed_conversation_gets_back_the_folders_it_is_given() {
    let world = World::default();
    let host = world.host();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut later = widening(&host, &seen);
    later.add_folder("/srv/web");
    let resumed = crate::Resumed {
        folders: vec!["/srv/api".to_string(), "/srv/web".to_string()],
        ..crate::Resumed::default()
    };
    later.resume("1-abc", resumed).unwrap();
    assert_eq!(
        later.folders(),
        ["/srv/web".to_string(), "/srv/api".to_string()]
    );
    assert_eq!(seen.lock().unwrap().len(), 2);
}
