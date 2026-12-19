use crate::workflow::dispatch::{dispatch, listens};
use crate::workflow::testing::{Probe, number, text};
use sdk::workflow::hook::Event;
use sdk::workflow::{Failure, Hook, HookCtx, HookResult, SpanRef, Update};

fn ctx(node: Option<&str>) -> HookCtx<'_> {
    HookCtx {
        run: "r1",
        workflow: "w",
        version: 1,
        node,
        visit: 1,
        attempt: 1,
        span: SpanRef::default(),
    }
}

fn pre_step() -> Event {
    Event::PreStep {
        input: number(1.0),
        state: text("state"),
    }
}

fn hooks(probes: Vec<Probe>) -> Vec<Box<dyn Hook>> {
    probes
        .into_iter()
        .map(|probe| Box::new(probe) as Box<dyn Hook>)
        .collect()
}

#[test]
fn each_update_reaches_the_next_hook_and_notes_add_up() {
    let first = Probe::on("PreStep", |_| {
        let mut result = HookResult::update(Update::Input(number(2.0)));
        result.notes.push("first".to_string());
        Ok(result)
    });
    let second = Probe::on("PreStep", |_| Ok(HookResult::note("second")));
    let seen = second.seen();
    let dispatched = dispatch(&hooks(vec![first, second]), &ctx(Some("a")), pre_step());
    assert_eq!(dispatched.notes, ["first", "second"]);
    assert_eq!(
        seen.lock().unwrap()[0].1,
        Event::PreStep {
            input: number(2.0),
            state: text("state"),
        }
    );
    assert_eq!(dispatched.value(), Some(number(2.0)));
}

#[test]
fn a_block_wins_and_stops_the_hooks_after_it() {
    let blocking = Probe::on("PreStep", |_| Ok(HookResult::block("over budget")));
    let after = Probe::watching("PreStep");
    let seen = after.seen();
    let dispatched = dispatch(&hooks(vec![blocking, after]), &ctx(Some("a")), pre_step());
    assert_eq!(dispatched.block.as_deref(), Some("over budget"));
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_hook_that_errs_blocks_at_pre_step_and_is_a_note_elsewhere() {
    let erring = || Probe::on("PreStep", |_| Err("crashed".to_string()));
    let dispatched = dispatch(&hooks(vec![erring()]), &ctx(Some("a")), pre_step());
    let block = dispatched.block.unwrap();
    assert!(
        block.contains("PreStep hook probe failed: crashed"),
        "{block}"
    );
    let erring = Probe::on("PostStep", |_| Err("crashed".to_string()));
    let posted = Event::PostStep { output: text("x") };
    let dispatched = dispatch(&hooks(vec![erring]), &ctx(Some("a")), posted.clone());
    assert_eq!(dispatched.block, None);
    assert_eq!(dispatched.event, posted);
    assert!(dispatched.notes[0].contains("failed: crashed"));
}

#[test]
fn an_update_the_event_does_not_take_is_ignored_with_a_note() {
    let wrong = Probe::on("PostStep", |_| {
        Ok(HookResult::update(Update::Failure(Failure::new("no"))))
    });
    let posted = Event::PostStep { output: text("x") };
    let dispatched = dispatch(&hooks(vec![wrong]), &ctx(Some("a")), posted.clone());
    assert_eq!(dispatched.event, posted);
    assert!(dispatched.notes[0].contains("does not take"));
}

#[test]
fn a_hook_kept_to_some_steps_sees_only_those() {
    let kept = Probe::watching("PreStep").only(&["b"]);
    let seen = kept.seen();
    let held = hooks(vec![kept]);
    dispatch(&held, &ctx(Some("a")), pre_step());
    dispatch(&held, &ctx(None), pre_step());
    assert!(seen.lock().unwrap().is_empty());
    dispatch(&held, &ctx(Some("b")), pre_step());
    assert_eq!(seen.lock().unwrap().len(), 1);
    assert!(listens(&held, "PreStep", Some("b")));
    assert!(!listens(&held, "PreStep", Some("a")));
    assert!(!listens(&held, "PostStep", Some("b")));
}

#[test]
fn a_failure_update_marks_the_failure_and_comes_back_out() {
    let marking = Probe::on("StepError", |_| {
        Ok(HookResult::update(Update::Failure(Failure::fatal("stop"))))
    });
    let failed = Event::StepError {
        failure: Failure::new("busy"),
    };
    let dispatched = dispatch(&hooks(vec![marking]), &ctx(Some("a")), failed);
    assert_eq!(dispatched.clone().failure(), Some(Failure::fatal("stop")));
    assert_eq!(dispatched.value(), None);
}
