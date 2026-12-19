use crate::workflow::testing::{Oracle, Probe, RUN, Rig, begin, number, text};
use json::Value;
use sdk::workflow::hook::Event as Moment;
use sdk::workflow::{
    Entry, Event, Failure, HookResult, Journal, Outcome, Policy, Retry, StepCall, Update,
};
use std::collections::BTreeMap;
use std::sync::Mutex;
use testkit::workflow::{MemoryJournal, NOW_MS, ScriptedSteps, workflow};

fn line() -> Vec<sdk::workflow::Definition> {
    vec![workflow("line").chain(&["a", "b"]).build()]
}

fn failures(rig: &Rig) -> Vec<Failure> {
    let events = rig.journal.events(RUN).into_iter();
    events
        .filter_map(|event| match event {
            Event::StepFailed { failure, .. } => Some(failure),
            _ => None,
        })
        .collect()
}

#[test]
fn a_run_start_hook_replaces_the_input_before_it_is_written() {
    let hook = Probe::on("RunStart", |_| {
        Ok(HookResult::update(Update::Input(number(9.0))))
    });
    let rig = Rig::new(line()).hook(hook);
    let steps = Oracle::echo();
    begin(&rig.run(&steps), "line", number(1.0)).unwrap();
    assert_eq!(steps.calls()[0].input, number(9.0));
    let Event::WorkflowStarted { input, .. } = &rig.journal.events(RUN)[0] else {
        panic!("the run begins with WorkflowStarted");
    };
    assert_eq!(*input, number(9.0));
}

#[test]
fn a_start_repeated_with_the_input_a_run_start_hook_rewrote_resumes_and_another_is_refused() {
    let hook = Probe::on("RunStart", |_| {
        Ok(HookResult::update(Update::Input(number(9.0))))
    });
    let rig = Rig::new(line()).hook(hook);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let first = begin(&run, "line", number(1.0)).unwrap();
    let again = begin(&run, "line", number(1.0)).unwrap();
    assert_eq!(again.outcome, first.outcome);
    assert_eq!(steps.ran(), ["a", "b"]);
    let Event::WorkflowStarted { input, given, .. } = &rig.journal.events(RUN)[0] else {
        panic!("the run begins with WorkflowStarted");
    };
    assert_eq!((input, given), (&number(9.0), &Some(number(1.0))));
    let other = begin(&run, "line", number(2.0)).unwrap_err();
    assert!(other.contains("another start"), "{other}");
    let rewritten = begin(&run, "line", number(9.0)).unwrap_err();
    assert!(rewritten.contains("another start"), "{rewritten}");
}

#[test]
fn a_run_start_hook_that_leaves_the_input_as_it_was_records_no_given_input() {
    let hook = Probe::on("RunStart", |_| {
        Ok(HookResult::update(Update::Input(number(1.0))))
    });
    let rig = Rig::new(line()).hook(hook);
    begin(&rig.run(&Oracle::echo()), "line", number(1.0)).unwrap();
    let Event::WorkflowStarted { given, .. } = &rig.journal.events(RUN)[0] else {
        panic!("the run begins with WorkflowStarted");
    };
    assert_eq!(*given, None);
}

#[test]
fn a_run_start_hook_that_blocks_refuses_the_run() {
    let hook = Probe::on("RunStart", |_| Ok(HookResult::block("closed today")));
    let rig = Rig::new(line()).hook(hook);
    let steps = Oracle::echo();
    let error = begin(&rig.run(&steps), "line", Value::Null).unwrap_err();
    assert!(error.contains("closed today"), "{error}");
    assert!(rig.journal.events(RUN).is_empty());
}

#[test]
fn a_pre_step_block_fails_the_attempt_without_running_the_step() {
    let hook = Probe::on("PreStep", |_| Ok(HookResult::block("over budget"))).only(&["b"]);
    let rig = Rig::new(line()).hook(hook);
    let steps = Oracle::echo();
    let outcome = begin(&rig.run(&steps), "line", Value::Null)
        .unwrap()
        .outcome;
    assert!(matches!(outcome, Outcome::Failed(_)));
    assert_eq!(steps.ran(), ["a"]);
    let failure = &failures(&rig)[0];
    assert_eq!((failure.kind.as_str(), failure.fatal), ("blocked", false));
    assert_eq!(failure.message, "over budget");
}

#[test]
fn a_pre_step_update_replaces_the_input_the_step_gets_and_the_journal_keeps() {
    let hook = Probe::on("PreStep", |event| match event {
        Moment::PreStep { input, .. } => Ok(HookResult::update(Update::Input(Value::Array(vec![
            input.clone(),
        ])))),
        _ => Ok(HookResult::default()),
    });
    let rig = Rig::new(line()).hook(hook);
    let steps = Oracle::echo();
    begin(&rig.run(&steps), "line", number(1.0)).unwrap();
    assert_eq!(steps.calls()[0].input, Value::Array(vec![number(1.0)]));
    let scheduled = rig
        .journal
        .events(RUN)
        .into_iter()
        .find_map(|event| match event {
            Event::StepScheduled { input, .. } => Some(input),
            _ => None,
        });
    assert_eq!(scheduled, Some(Value::Array(vec![number(1.0)])));
}

#[test]
fn a_post_step_update_masks_the_output_before_it_is_written() {
    let hook = Probe::on("PostStep", |_| {
        Ok(HookResult::update(Update::Output(text("***"))))
    })
    .only(&["a"]);
    let rig = Rig::new(line()).hook(hook);
    let steps = Oracle::new(|call| Ok(text(&format!("secret of {}", call.node))));
    begin(&rig.run(&steps), "line", Value::Null).unwrap();
    assert_eq!(steps.calls()[1].input, text("***"));
    let outputs: Vec<Value> = rig
        .journal
        .events(RUN)
        .into_iter()
        .filter_map(|event| match event {
            Event::StepCompleted { output, .. } => Some(output),
            _ => None,
        })
        .collect();
    assert_eq!(outputs, [text("***"), text("secret of b")]);
}

#[test]
fn a_step_error_hook_may_mark_the_failure_fatal_so_it_is_not_retried() {
    let def = workflow("pay")
        .step("charge")
        .policy(Policy {
            retry: Retry {
                max_attempts: 3,
                ..Retry::default()
            },
            ..Policy::default()
        })
        .build();
    let hook = Probe::on("StepError", |event| match event {
        Moment::StepError { failure } => Ok(HookResult::update(Update::Failure(Failure {
            fatal: true,
            ..failure.clone()
        }))),
        _ => Ok(HookResult::default()),
    });
    let rig = Rig::new(vec![def]).hook(hook);
    let steps = ScriptedSteps::new().fails("charge", Failure::new("card stolen"));
    let outcome = begin(&rig.run(&steps), "pay", Value::Null).unwrap().outcome;
    assert!(matches!(outcome, Outcome::Failed(_)));
    assert_eq!(steps.calls().len(), 1);
    assert!(failures(&rig)[0].fatal);
}

#[test]
fn an_erring_hook_blocks_at_pre_step_and_is_only_a_note_at_post_step() {
    let pre = Probe::on("PreStep", |_| Err("budget store down".to_string())).only(&["b"]);
    let post = Probe::on("PostStep", |_| Err("mask list down".to_string()));
    let rig = Rig::new(line()).hook(pre).hook(post);
    let steps = Oracle::echo();
    begin(&rig.run(&steps), "line", Value::Null).unwrap();
    assert_eq!(steps.ran(), ["a"]);
    let failure = &failures(&rig)[0];
    assert_eq!(failure.kind, "blocked");
    assert!(failure.message.contains("budget store down"));
    let notes = rig.notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("PostStep hook probe failed: mask list down"))
    );
    let completed = rig
        .journal
        .events(RUN)
        .into_iter()
        .find_map(|event| match event {
            Event::StepCompleted { output, .. } => Some(output),
            _ => None,
        });
    assert_eq!(completed, Some(text("a#1")));
}

#[test]
fn the_lifecycle_events_fire_with_what_each_carries() {
    let transition = Probe::watching("Transition");
    let parked = Probe::watching("Parked");
    let resumed = Probe::watching("Resumed");
    let ended = Probe::watching("RunEnd");
    let noted = Probe::on("Parked", |_| Ok(HookResult::note("parked here")));
    let seen = [&transition, &parked, &resumed, &ended].map(Probe::seen);
    let def = workflow("nap")
        .step("a")
        .next("nap")
        .sleep("nap", 1_000)
        .next("b")
        .step("b")
        .build();
    let rig = Rig::new(vec![def])
        .hook(transition)
        .hook(parked)
        .hook(resumed)
        .hook(ended)
        .hook(noted);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let first = begin(&run, "nap", Value::Null).unwrap().outcome;
    rig.clock.set(NOW_MS + 1_000);
    run.resume(RUN).unwrap().unwrap();
    let [transition, parked, resumed, ended] = seen.map(|seen| seen.lock().unwrap().clone());
    let Moment::Transition { from, to, diff } = &transition[0].1 else {
        panic!("a transition is seen");
    };
    assert_eq!((from.as_str(), to.as_str()), ("a", "nap"));
    assert_eq!(diff.added, ["steps.a"]);
    assert_eq!(transition.len(), 2);
    let Outcome::Parked { wake, .. } = first else {
        panic!("the run parks");
    };
    assert_eq!(
        parked[0].1,
        Moment::Parked {
            wake,
            signals: Vec::new()
        }
    );
    assert_eq!(resumed, [(None, Moment::Resumed { at: NOW_MS + 1_000 })]);
    assert_eq!(
        ended,
        [(
            None,
            Moment::RunEnd {
                outcome: Outcome::Completed(text("b#1"))
            }
        )]
    );
    assert_eq!(rig.notes(), ["parked here"]);
}

struct Crashing {
    inner: MemoryJournal,
    left: Mutex<Option<usize>>,
}

impl Journal for Crashing {
    fn read(&self, run: &str) -> Result<Vec<Entry>, String> {
        self.inner.read(run)
    }

    fn append(&self, run: &str, expected: u64, entries: &[Entry]) -> Result<(), String> {
        let mut left = self.left.lock().unwrap();
        match left.as_mut() {
            Some(0) => return Err("the disk is full".to_string()),
            Some(count) => *count -= 1,
            None => {}
        }
        self.inner.append(run, expected, entries)
    }
}

fn crashy() -> Vec<sdk::workflow::Definition> {
    let retrying = Policy {
        retry: Retry {
            max_attempts: 2,
            ..Retry::default()
        },
        ..Policy::default()
    };
    let shop = workflow("shop")
        .step("charge")
        .policy(retrying)
        .undo("refund")
        .next("fan")
        .parallel("fan", &["x", "y"], sdk::workflow::Join::All)
        .next("kid")
        .sub("kid", "pack", 1)
        .next("ship")
        .step("x")
        .step("y")
        .step("ship")
        .step("refund")
        .build();
    let pack = workflow("pack")
        .step("box")
        .next("nap")
        .sleep("nap", 500)
        .build();
    vec![shop, pack]
}

fn answer(call: &StepCall) -> Result<Value, Failure> {
    match (call.node.as_str(), call.attempt) {
        ("charge", 1) => Err(Failure::new("busy")),
        ("ship", _) => Err(Failure::fatal("no truck")),
        (node, attempt) => Ok(text(&format!("{node}#{attempt}"))),
    }
}

fn drive(rig: &Rig, steps: &Oracle, journal: &Crashing) -> Result<Outcome, String> {
    let run = crate::workflow::Run::new(rig.host_on(steps, journal));
    let mut outcome = begin(&run, "shop", text("order"))?.outcome;
    while let Outcome::Parked {
        wake: Some(wake), ..
    } = outcome
    {
        rig.clock.set(wake);
        outcome = run.resume(RUN)?.ok_or("the run was carried elsewhere")?;
    }
    Ok(outcome)
}

fn keyed(calls: &[StepCall], keys: &mut BTreeMap<(String, u32, u32), String>) {
    for call in calls {
        let held = keys
            .entry((call.node.clone(), call.visit, call.attempt))
            .or_insert_with(|| call.key.clone());
        assert_eq!(*held, call.key, "{} ran under two keys", call.node);
    }
}

#[test]
fn a_run_that_crashes_after_any_append_finishes_on_a_fresh_resume_with_the_same_history() {
    let whole = Rig::new(crashy());
    let steps = Oracle::new(answer);
    let journal = Crashing {
        inner: MemoryJournal::new(),
        left: Mutex::new(None),
    };
    let outcome = drive(&whole, &steps, &journal).unwrap();
    assert!(matches!(outcome, Outcome::Failed(_)));
    let history: Vec<Vec<Entry>> = journal
        .inner
        .runs()
        .iter()
        .map(|run| journal.inner.entries(run))
        .collect();
    let mut keys = BTreeMap::new();
    keyed(&steps.calls(), &mut keys);
    let appends = journal.inner.appends().len();
    assert!(appends > 10, "{appends}");
    for crash in 0..appends {
        let rig = Rig::new(crashy());
        let steps = Oracle::new(answer);
        let journal = Crashing {
            inner: MemoryJournal::new(),
            left: Mutex::new(Some(crash)),
        };
        let interrupted = drive(&rig, &steps, &journal);
        assert!(
            interrupted.is_err(),
            "the run should crash after {crash} appends"
        );
        *journal.left.lock().unwrap() = None;
        let finished = drive(&rig, &steps, &journal).unwrap();
        assert_eq!(
            finished, outcome,
            "the outcome differs after a crash at {crash}"
        );
        let replayed: Vec<Vec<Entry>> = journal
            .inner
            .runs()
            .iter()
            .map(|run| journal.inner.entries(run))
            .collect();
        assert_eq!(
            replayed, history,
            "the history differs after a crash at {crash}"
        );
        keyed(&steps.calls(), &mut keys);
    }
}
