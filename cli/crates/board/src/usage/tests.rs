use super::{Contained, Gauges, Glance, KEPT, Share, Usage, spent, split};
use crate::people::Person;
use crate::store::{Listeners, Store};
use crate::testing::Scratch;
use crate::value::{list, text, whole};
use access::Role;
use json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

struct Fake {
    ticks: AtomicU64,
    broken: Mutex<bool>,
}

impl Gauges for Fake {
    fn glance(&self) -> Glance {
        let at = self.ticks.fetch_add(100, Ordering::SeqCst);
        let broken = *self.broken.lock().unwrap();
        let told = |share: Share| {
            if broken {
                Err("no".to_string())
            } else {
                Ok(share)
            }
        };
        Glance {
            memory: told((1, 4)),
            ticks: told((at / 2, at)),
            cores: 4,
        }
    }

    fn disk(&self) -> Result<Share, String> {
        Ok((1, 2))
    }

    fn containers(&self) -> Result<Vec<Contained>, String> {
        Ok(Vec::new())
    }
}

fn usage() -> (Usage, Arc<Fake>) {
    let fake = Arc::new(Fake {
        ticks: AtomicU64::new(0),
        broken: Mutex::new(false),
    });
    let usage = Usage::default();
    let _ = usage.gauges.set(fake.clone());
    (usage, fake)
}

fn contained(name: &str, task: &str, memory: u64) -> Contained {
    Contained {
        name: name.to_string(),
        task: task.to_string(),
        memory,
        processor: 10.0,
    }
}

#[test]
fn the_processor_is_what_it_did_since_the_look_before() {
    assert_eq!(spent(Some((10, 100)), (60, 200)), Some(50.0));
    assert_eq!(spent(None, (60, 200)), None);
    assert_eq!(spent(Some((60, 200)), (60, 200)), None);
    assert_eq!(spent(Some((60, 200)), (0, 10)), None);
}

#[test]
fn the_last_hour_is_kept_and_nothing_before_it() {
    let (usage, fake) = usage();
    for _ in 0..KEPT + 20 {
        usage.sample();
    }
    let history = usage.history();
    let points = history.as_array().unwrap();
    assert_eq!(points.len(), KEPT);
    assert_eq!(points[0].get("processor"), Some(&Value::Number(50.0)));
    assert_eq!(points[0].get("memory"), Some(&Value::Number(25.0)));
    *fake.broken.lock().unwrap() = true;
    usage.sample();
    let history = usage.history();
    let last = history.as_array().unwrap().last().unwrap();
    assert_eq!(last.get("memory"), Some(&Value::Null));
}

#[test]
fn a_look_keeps_the_share_it_had_when_no_time_went_by() {
    let (usage, fake) = usage();
    usage.sample();
    let first = usage.processor(&fake.glance());
    assert_eq!(first.get("share"), Some(&Value::Number(50.0)));
    fake.ticks.store(100, Ordering::SeqCst);
    let again = usage.processor(&fake.glance());
    assert_eq!(again.get("share"), Some(&Value::Number(50.0)));
    *fake.broken.lock().unwrap() = true;
    assert_eq!(text(&usage.processor(&fake.glance()), "problem"), "no");
}

#[test]
fn the_sandboxes_of_a_task_are_added_up_and_the_rest_keep_their_own_names() {
    let folder = Scratch::new("usage");
    let cards = r#"[{"id":"t1","title":"Refunds","column":"working","owner":{"id":"ana"}}]"#;
    folder.write("cards.json", cards);
    let (store, _writer) = Store::open(&folder.0, None, Listeners::default()).unwrap();
    let person = |id: &str| Person {
        id: id.to_string(),
        name: id.to_string(),
        role: Role::Admin,
        alone: true,
    };
    let found = [
        contained("web", "", 5),
        contained("one", "t1", 3),
        contained("two", "t1", 4),
        contained("gone", "t9", 9),
    ];
    let (tasks, others) = split(&found, &store, &person("ana"));
    let tasks = tasks.as_array().unwrap();
    assert_eq!((tasks.len(), whole(&tasks[0], "memory")), (1, Some(7)));
    assert_eq!(text(&tasks[0], "title"), "Refunds");
    let names = others.as_array().unwrap().iter();
    let names: Vec<&str> = names.map(|each| text(each, "name")).collect();
    assert_eq!(names, ["gone", "web"]);
    let (hidden, _) = split(&found, &store, &person("bia"));
    assert!(!hidden.to_json().contains("Refunds") && list(&hidden, "").is_empty());
    store.close();
}
