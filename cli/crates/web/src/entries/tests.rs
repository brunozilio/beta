use super::{BEFORE, Entries, Entry, HOUR, SELDOM, UNUSED, WHOLE, now};
use access::{Ledger, Principal, Role};
use json::Value;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Paper {
    kept: Mutex<Option<Value>>,
    writes: Mutex<usize>,
}

impl Paper {
    fn writes(&self) -> usize {
        *self.writes.lock().unwrap()
    }
}

impl Ledger for Paper {
    fn read(&self) -> Value {
        self.kept.lock().unwrap().clone().unwrap_or(Value::Null)
    }

    fn write(&self, entries: &Value) {
        *self.kept.lock().unwrap() = Some(entries.clone());
        *self.writes.lock().unwrap() += 1;
    }
}

fn ana() -> Principal {
    Principal {
        id: "ana".to_string(),
        name: "ana".to_string(),
        role: Role::Operator,
    }
}

fn aged(made: u64, until: u64) -> Entry {
    Entry {
        until,
        made,
        ..Entry::renewing(ana(), "mark".to_string())
    }
}

fn near(left: u32, wanted: u64) -> bool {
    u64::from(left).abs_diff(wanted) <= 5
}

#[test]
fn an_entry_ends_after_fourteen_days_unused_and_using_it_begins_them_again() {
    let mut entries = Entries::default();
    let now = now();
    let used = entries.put(aged(now - 20 * 24 * HOUR, now + 60)).unwrap();
    assert!(near(entries.left(&used), 60));
    entries.renew(&used);
    assert!(near(entries.left(&used), UNUSED));
    let unused = entries.put(aged(now - UNUSED, now)).unwrap();
    entries.renew(&unused);
    assert_eq!((entries.get(&unused), entries.left(&unused)), (None, 0));
}

#[test]
fn no_use_keeps_an_entry_past_ninety_days_from_when_it_was_made() {
    let mut entries = Entries::default();
    let made = now() - 80 * 24 * HOUR;
    let entry = entries.put(aged(made, now() + 60)).unwrap();
    entries.renew(&entry);
    assert_eq!(entries.get(&entry).unwrap().until, made + WHOLE);
    entries.renew(&entry);
    assert_eq!(entries.get(&entry).unwrap().until, made + WHOLE);
}

#[test]
fn an_entry_used_all_the_time_is_written_once_an_hour_at_most_and_the_renewal_survives_a_restart() {
    let paper = Arc::new(Paper::default());
    let mut entries = Entries::kept_in(paper.clone());
    let entry = entries.put(Entry::renewing(ana(), "m".into())).unwrap();
    assert_eq!(paper.writes(), 1);
    for _ in 0..50 {
        entries.renew(&entry);
    }
    assert_eq!(paper.writes(), 1);
    let now = now();
    let late = entries.put(aged(now, now + UNUSED - SELDOM - 5)).unwrap();
    for _ in 0..50 {
        entries.renew(&late);
    }
    assert_eq!(paper.writes(), 3);
    let mut again = Entries::kept_in(paper.clone());
    assert!(near(again.left(&late), UNUSED));
    assert_eq!(again.get(&late), entries.get(&late));
}

#[test]
fn what_the_company_or_a_code_gave_never_renews() {
    let mut entries = Entries::default();
    let until = now() + 60;
    let entry = entries.put(Entry::ending(ana(), None, until)).unwrap();
    entries.renew(&entry);
    assert_eq!(entries.get(&entry).unwrap().until, until);
}

fn older(paper: &Paper, until: u64) {
    let Value::Array(kept) = paper.read() else {
        panic!("nothing kept");
    };
    let bare = |each: Value| {
        let Value::Object(fields) = each else {
            panic!("not an entry");
        };
        let fields = fields.into_iter().filter_map(|(name, value)| {
            let value = match name.as_str() {
                "made" | "renews" => return None,
                "until" => Value::Number(until as f64),
                _ => value,
            };
            Some((name, value))
        });
        Value::Object(fields.collect())
    };
    paper.write(&Value::Array(kept.into_iter().map(bare).collect()));
}

#[test]
fn an_entry_of_the_version_before_stays_inside_and_renews_from_its_first_use() {
    let paper = Arc::new(Paper::default());
    let mut before = Entries::kept_in(paper.clone());
    let entry = before.put(Entry::renewing(ana(), "m".into())).unwrap();
    older(&paper, now() + BEFORE - 60);
    let mut after = Entries::kept_in(paper.clone());
    assert!(near(after.left(&entry), BEFORE - 60));
    after.renew(&entry);
    assert!(near(after.left(&entry), UNUSED));
}

#[test]
fn a_connection_or_a_company_entry_of_the_version_before_keeps_its_own_end() {
    let paper = Arc::new(Paper::default());
    for (mark, lasts) in [(Some("m".to_string()), 60 * 24 * HOUR), (None, 8 * HOUR)] {
        let mut before = Entries::kept_in(paper.clone());
        let entry = before.put(Entry::ending(ana(), mark, now() + 60)).unwrap();
        older(&paper, now() + lasts);
        let mut after = Entries::kept_in(paper.clone());
        after.renew(&entry);
        assert!(near(after.left(&entry), lasts), "{lasts}");
        after.remove(&entry);
    }
}

#[test]
fn a_person_s_eleventh_entry_takes_the_place_of_the_one_unused_the_longest() {
    let mut entries = Entries::default();
    let now = now();
    let day = |days: u64| now - days * 24 * HOUR;
    let oldest = entries.put(aged(day(40), day(0) + UNUSED - 60)).unwrap();
    let idle = entries.put(aged(day(9), day(9) + UNUSED)).unwrap();
    let made: Vec<String> = (0..9)
        .map(|_| entries.put(Entry::renewing(ana(), "m".into())).unwrap())
        .collect();
    assert_eq!(entries.get(&idle), None);
    for each in made.iter().chain([&oldest]) {
        assert!(entries.get(each).is_some());
    }
}

#[test]
fn only_the_same_person_s_other_browsers_end_and_never_their_apps() {
    let mut entries = Entries::default();
    let bia = Principal {
        id: "bia".to_string(),
        ..ana()
    };
    let link = crate::links::Link {
        id: "l1".to_string(),
        client: "c1".to_string(),
        name: "App".to_string(),
        scopes: Vec::new(),
        squad: None,
        renews: true,
    };
    let entry = |person: Principal| Entry::renewing(person, "m".to_string());
    let here = entries.put(entry(ana())).unwrap();
    let there = entries.put(entry(ana())).unwrap();
    let app = entries.put(entry(ana()).linked(link)).unwrap();
    let other = entries.put(entry(bia)).unwrap();
    entries.alone(&here, "ana");
    assert!(entries.get(&there).is_none());
    for kept in [&here, &app, &other] {
        assert!(entries.get(kept).is_some());
    }
    entries.close("ana");
    assert!(entries.get(&here).is_none() && entries.get(&app).is_none());
    assert!(entries.get(&other).is_some());
}
