use crate::workflow::testing::{Oracle, RUN, Rig, begin, text};
use json::Value;
use sdk::workflow::{Failure, Outcome};
use testkit::workflow::workflow;

const KID: &str = "r1/kid.1";

fn approval() -> sdk::workflow::Definition {
    workflow("approval")
        .signal("wait", "go", None)
        .next("ok")
        .step("ok")
        .build()
}

fn order() -> sdk::workflow::Definition {
    workflow("order")
        .step("a")
        .next("kid")
        .sub("kid", "approval", 1)
        .next("ship")
        .step("ship")
        .build()
}

fn parked(rig: &Rig, steps: &Oracle, workflow: &str) {
    let outcome = begin(&rig.run(steps), workflow, Value::Null)
        .unwrap()
        .outcome;
    assert!(matches!(outcome, Outcome::Parked { .. }), "{outcome:?}");
}

#[test]
fn a_child_signalled_by_its_own_id_carries_its_parent_on_and_answers_its_own_outcome() {
    let rig = Rig::new(vec![approval(), order()]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "order");
    let outcome = rig.run(&steps).signal(KID, "go", Value::Null).unwrap();
    assert_eq!(outcome, Some(Outcome::Completed(text("ok#1"))));
    assert_eq!(rig.names(RUN).last(), Some(&"WorkflowCompleted"));
    let shipped = Outcome::Completed(text("ship#1"));
    assert_eq!(rig.carried(), vec![(RUN.to_string(), shipped)]);
}

#[test]
fn a_child_that_fails_hands_its_failure_to_the_parent_which_takes_its_on_error_path() {
    let order = workflow("order")
        .sub("kid", "approval", 1)
        .on_error("recover")
        .next("ship")
        .step("ship")
        .step("recover")
        .build();
    let rig = Rig::new(vec![approval(), order]);
    let steps = Oracle::new(|call| match call.node.as_str() {
        "ok" => Err(Failure::fatal("no stock")),
        node => Ok(text(node)),
    });
    parked(&rig, &steps, "order");
    let outcome = rig.run(&steps).signal(KID, "go", Value::Null).unwrap();
    assert!(matches!(outcome, Some(Outcome::Failed(_))), "{outcome:?}");
    assert_eq!(rig.names(RUN).last(), Some(&"WorkflowCompleted"));
    assert_eq!(steps.ran(), vec!["ok", "recover"]);
    let recovered = Outcome::Completed(text("recover"));
    assert_eq!(rig.carried(), vec![(RUN.to_string(), recovered)]);
}

#[test]
fn a_child_cancelled_by_its_own_id_fails_a_parent_with_no_on_error() {
    let rig = Rig::new(vec![approval(), order()]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "order");
    let outcome = rig.run(&steps).cancel(KID, None).unwrap();
    assert_eq!(outcome, Some(Outcome::Cancelled));
    assert_eq!(rig.names(RUN).last(), Some(&"WorkflowFailed"));
    let carried = rig.carried();
    assert!(
        matches!(carried.as_slice(), [(run, Outcome::Failed(failure))] if run == RUN && failure.kind == "cancelled"),
        "{carried:?}"
    );
}

#[test]
fn a_grandchild_that_ends_carries_every_run_above_it_to_its_end() {
    let middle = workflow("middle")
        .sub("low", "approval", 1)
        .next("done")
        .step("done")
        .build();
    let top = workflow("top").sub("mid", "middle", 1).build();
    let rig = Rig::new(vec![approval(), middle, top]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "top");
    let outcome = rig.run(&steps).signal("r1/mid.1/low.1", "go", Value::Null);
    assert_eq!(outcome.unwrap(), Some(Outcome::Completed(text("ok#1"))));
    assert_eq!(rig.names("r1/mid.1").last(), Some(&"WorkflowCompleted"));
    assert_eq!(rig.names(RUN).last(), Some(&"WorkflowCompleted"));
    let done = Outcome::Completed(text("done#1"));
    let carried = vec![
        ("r1/mid.1".to_string(), done.clone()),
        (RUN.to_string(), done),
    ];
    assert_eq!(rig.carried(), carried);
}

#[test]
fn a_parent_that_parks_again_stops_the_chain_and_reports_where_it_parked() {
    let order = workflow("order")
        .sub("kid", "approval", 1)
        .next("later")
        .signal("later", "more", None)
        .build();
    let top = workflow("top").sub("mid", "order", 1).build();
    let rig = Rig::new(vec![approval(), order, top]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "top");
    let child = "r1/mid.1/kid.1";
    rig.run(&steps).signal(child, "go", Value::Null).unwrap();
    let carried = rig.carried();
    assert!(
        matches!(carried.as_slice(), [(run, Outcome::Parked { .. })] if run == "r1/mid.1"),
        "{carried:?}"
    );
    assert_eq!(rig.names(RUN).last(), Some(&"ChildStarted"));
}

#[test]
fn a_parent_another_call_carries_is_only_told_to_look_again() {
    let rig = Rig::new(vec![approval(), order()]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "order");
    let before = rig.journal.entries(RUN).len();
    assert!(rig.carrying.claim(RUN));
    let outcome = rig.run(&steps).signal(KID, "go", Value::Null).unwrap();
    assert_eq!(outcome, Some(Outcome::Completed(text("ok#1"))));
    assert_eq!(rig.journal.entries(RUN).len(), before);
    assert!(rig.carried().is_empty());
    assert!(
        !rig.carrying.release(RUN),
        "the carrying call was not told to look again"
    );
    assert!(rig.carrying.release(RUN));
}

#[test]
fn a_child_that_parks_again_or_a_run_whose_id_only_looks_like_a_child_carries_nothing_else_on() {
    let twice = workflow("approval")
        .signal("wait", "go", None)
        .next("again")
        .signal("again", "go", None)
        .build();
    let rig = Rig::new(vec![twice, order()]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "order");
    let before = rig.journal.entries(RUN).len();
    let outcome = rig.run(&steps).signal(KID, "go", Value::Null).unwrap();
    assert!(
        matches!(outcome, Some(Outcome::Parked { .. })),
        "{outcome:?}"
    );
    assert_eq!(rig.journal.entries(RUN).len(), before);
    let lone = rig.run(&steps).start(crate::workflow::Start {
        workflow: "approval".to_string(),
        version: None,
        run: Some("r1/elsewhere.1".to_string()),
        input: Value::Null,
    });
    assert!(lone.is_ok());
    rig.run(&steps)
        .signal("r1/elsewhere.1", "go", Value::Null)
        .unwrap();
    rig.run(&steps)
        .signal("r1/elsewhere.1", "go", Value::Null)
        .unwrap();
    assert_eq!(
        rig.names("r1/elsewhere.1").last(),
        Some(&"WorkflowCompleted")
    );
    assert_eq!(rig.journal.entries(RUN).len(), before);
    assert!(rig.carried().is_empty());
    assert!(rig.notes().is_empty(), "{:?}", rig.notes());
}

#[test]
fn a_parent_that_cannot_be_carried_on_leaves_a_note_and_the_child_still_answers() {
    let rig = Rig::new(vec![approval(), order()]);
    let steps = Oracle::echo();
    parked(&rig, &steps, "order");
    let alone = Rig::new(vec![approval()]);
    for run in rig.journal.runs() {
        alone.journal.seed(&run, rig.journal.events(&run));
    }
    let outcome = alone.run(&steps).signal(KID, "go", Value::Null).unwrap();
    assert_eq!(outcome, Some(Outcome::Completed(text("ok#1"))));
    let notes = alone.notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("its parent could not be carried on")
                && note.contains("register order")),
        "{notes:?}"
    );
}
