use crate::workflow::journal::{append_first, append_late, stamp};
use crate::workflow::testing::{Oracle, RUN, Rig, begin, text};
use json::Value;
use sdk::workflow::{Entry, Event, Journal, Outcome};
use std::sync::Mutex;
use testkit::workflow::{MemoryJournal, workflow};

type Trigger = Box<dyn Fn(&[Entry]) -> bool + Send + Sync>;

struct Racing {
    inner: MemoryJournal,
    when: Trigger,
    raced: Mutex<bool>,
    event: Event,
}

fn signal() -> Event {
    Event::SignalReceived {
        name: "elsewhere".to_string(),
        payload: Value::Null,
    }
}

impl Racing {
    fn when(trigger: impl Fn(&[Entry]) -> bool + Send + Sync + 'static) -> Racing {
        Racing {
            inner: MemoryJournal::new(),
            when: Box::new(trigger),
            raced: Mutex::new(false),
            event: signal(),
        }
    }

    fn with(mut self, event: Event) -> Racing {
        self.event = event;
        self
    }
}

impl Journal for Racing {
    fn read(&self, run: &str) -> Result<Vec<Entry>, String> {
        self.inner.read(run)
    }

    fn append(&self, run: &str, expected: u64, entries: &[Entry]) -> Result<(), String> {
        let mut raced = self.raced.lock().unwrap();
        if !*raced && (self.when)(entries) {
            *raced = true;
            let event = self.event.clone();
            self.inner
                .append(run, expected, &stamp(vec![event], expected, 0))?;
        }
        drop(raced);
        self.inner.append(run, expected, entries)
    }
}

fn holds(name: &'static str) -> impl Fn(&[Entry]) -> bool + Send + Sync {
    move |entries| entries.iter().any(|entry| entry.event.name() == name)
}

#[test]
fn a_results_append_that_meets_another_worker_is_tried_again_at_the_new_end() {
    let rig = Rig::new(vec![workflow("line").chain(&["a", "b"]).build()]);
    let journal = Racing::when(holds("StepCompleted"));
    let steps = Oracle::echo();
    let run = crate::workflow::Run::new(rig.host_on(&steps, &journal));
    let outcome = begin(&run, "line", Value::Null).unwrap().outcome;
    assert_eq!(outcome, Outcome::Completed(text("b#1")));
    let names: Vec<&str> = journal.inner.events(RUN).iter().map(Event::name).collect();
    assert!(names.contains(&"SignalReceived"));
    assert_eq!(steps.ran(), ["a", "b"]);
}

#[test]
fn a_start_group_that_meets_a_signal_or_a_cancel_is_decided_again_without_losing_either() {
    for (event, ended) in [
        (signal(), "WorkflowCompleted"),
        (Event::CancelRequested { reason: None }, "WorkflowCancelled"),
    ] {
        let rig = Rig::new(vec![workflow("line").chain(&["a", "b"]).build()]);
        let journal = Racing::when(holds("StepScheduled")).with(event.clone());
        let steps = Oracle::echo();
        let run = crate::workflow::Run::new(rig.host_on(&steps, &journal));
        begin(&run, "line", Value::Null).unwrap();
        let names: Vec<&str> = journal.inner.events(RUN).iter().map(Event::name).collect();
        assert_eq!(
            names.iter().filter(|name| **name == event.name()).count(),
            1,
            "{names:?}"
        );
        assert_eq!(names.last(), Some(&ended), "{names:?}");
        let scheduled = names
            .iter()
            .filter(|name| **name == "StepScheduled")
            .count();
        assert_eq!(scheduled, steps.ran().len(), "{names:?}");
    }
}

#[test]
fn a_record_group_that_meets_a_signal_is_decided_again_and_the_run_goes_on() {
    let rig = Rig::new(vec![workflow("line").chain(&["a", "b"]).build()]);
    let journal = Racing::when(holds("Transitioned"));
    let steps = Oracle::echo();
    let run = crate::workflow::Run::new(rig.host_on(&steps, &journal));
    let outcome = begin(&run, "line", Value::Null).unwrap().outcome;
    assert_eq!(outcome, Outcome::Completed(text("b#1")));
    assert_eq!(steps.ran(), ["a", "b"]);
}

#[test]
fn a_start_group_that_meets_another_worker_stops_the_call_with_what_happened() {
    let rig = Rig::new(vec![workflow("line").step("a").build()]);
    let foreign = Event::TimerFired {
        timer: "theirs".to_string(),
    };
    let journal = Racing::when(holds("StepScheduled")).with(foreign);
    let steps = Oracle::echo();
    let run = crate::workflow::Run::new(rig.host_on(&steps, &journal));
    let error = begin(&run, "line", Value::Null).unwrap_err();
    assert!(
        error.contains("another worker advanced the run r1"),
        "{error}"
    );
    assert!(steps.ran().is_empty());
}

#[test]
fn a_late_append_that_no_longer_fits_the_run_is_not_forced_in() {
    let def = workflow("line").step("a").build();
    let journal = MemoryJournal::new();
    let started = Event::WorkflowStarted {
        name: "line".to_string(),
        version: 1,
        input: Value::Null,
        given: None,
    };
    let ended = Event::WorkflowCompleted {
        output: Value::Null,
    };
    journal.seed(RUN, vec![started, ended]);
    let late = Event::StepCompleted {
        node: "a".to_string(),
        visit: 1,
        attempt: 1,
        output: Value::Null,
    };
    let error = append_late(&journal, &def, RUN, 1, &[late], 0).unwrap_err();
    assert!(error.contains("another worker"), "{error}");
}

#[test]
fn a_failing_append_at_the_expected_end_is_the_journal_error_itself() {
    let journal = MemoryJournal::new();
    journal.fail_next("disk full");
    let entries = stamp(vec![Event::WorkflowCancelled], 0, 5);
    assert_eq!(entries[0].seq, 1);
    assert_eq!(
        append_first(&journal, RUN, 0, &entries).unwrap_err(),
        "disk full"
    );
    let def = workflow("line").step("a").build();
    journal.fail_next("disk full");
    let error = append_late(&journal, &def, RUN, 0, &[Event::WorkflowCancelled], 5).unwrap_err();
    assert_eq!(error, "disk full");
}
