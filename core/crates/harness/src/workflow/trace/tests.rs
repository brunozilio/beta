use crate::workflow::testing::{Oracle, RUN, Rig, Shared, begin, text};
use json::Value;
use sdk::workflow::{Failure, Span, Tracer, Work};
use std::sync::Arc;
use testkit::workflow::{RecordingTracer, workflow};

fn traced() -> (Rig, Arc<RecordingTracer>) {
    let tracer = Arc::new(RecordingTracer::new());
    let child = workflow("child").step("c").build();
    let parent = workflow("parent")
        .step("a")
        .next("kid")
        .sub("kid", "child", 1)
        .next("b")
        .step("b")
        .build();
    let rig = Rig::new(vec![child, parent]).traced(Shared(Arc::clone(&tracer)));
    (rig, tracer)
}

fn runs(spans: &[Span]) -> Vec<&Span> {
    let run = |span: &&Span| matches!(span.work, Work::Run { .. });
    spans.iter().filter(run).collect()
}

#[test]
fn each_call_files_a_run_span_with_its_step_spans_and_transitions_beneath_it() {
    let (rig, tracer) = traced();
    let steps = Oracle::new(|call| match call.node.as_str() {
        "b" => Err(Failure::fatal("broken")),
        node => Ok(text(node)),
    });
    begin(&rig.run(&steps), "parent", Value::Null).unwrap();
    let spans = tracer.spans();
    let runs = runs(&spans);
    assert_eq!(runs.len(), 2);
    let (child, parent) = (runs[0], runs[1]);
    assert_eq!(parent.parent, "");
    assert_eq!((parent.trace.len(), parent.id.len()), (32, 16));
    assert_eq!(
        (child.parent.as_str(), child.trace.as_str()),
        (parent.id.as_str(), parent.trace.as_str())
    );
    assert_eq!((child.run.as_str(), parent.run.as_str()), ("r1/kid.1", RUN));
    assert_eq!(
        parent.work,
        Work::Run {
            call: "start".to_string(),
            outcome: "failed".to_string()
        }
    );
    assert!(parent.error.as_deref().unwrap().contains("broken"));
    let marks: Vec<&str> = parent.marks.iter().map(|mark| mark.name.as_str()).collect();
    assert_eq!(marks, ["transition", "transition"]);
    let added = &parent.marks[0].attributes[2];
    assert_eq!(
        added,
        &(
            "workflow.state.added".to_string(),
            Value::Array(vec![text("steps.a")])
        )
    );
    assert_eq!(tracer.exports(), 1);
}

#[test]
fn each_step_attempt_files_a_span_under_the_run_that_made_it_with_failures_as_errors() {
    let (rig, tracer) = traced();
    let steps = Oracle::new(|call| match call.node.as_str() {
        "b" => Err(Failure::fatal("broken")),
        node => Ok(text(node)),
    });
    begin(&rig.run(&steps), "parent", Value::Null).unwrap();
    let spans = tracer.spans();
    let runs = runs(&spans);
    let (child, parent) = (runs[0], runs[1]);
    let step = |node: &str| {
        spans
            .iter()
            .find(|span| matches!(&span.work, Work::Step { node: named, .. } if named == node))
            .unwrap()
    };
    assert_eq!(step("a").parent, parent.id);
    assert_eq!(step("c").parent, child.id);
    assert_eq!(step("a").error, None);
    assert_eq!(step("b").error.as_deref(), Some("broken"));
    assert_eq!(
        (step("a").workflow.as_str(), step("a").version),
        ("parent", 1)
    );
}

struct Failing;

impl Tracer for Failing {
    fn record(&self, _: Span) {}

    fn export(&self) -> Result<(), String> {
        Err("the collector is down".to_string())
    }
}

#[test]
fn an_export_that_fails_is_one_note_and_the_run_goes_on() {
    let rig = Rig::new(vec![workflow("line").step("a").build()]).traced(Failing);
    let steps = Oracle::echo();
    let outcome = begin(&rig.run(&steps), "line", Value::Null)
        .unwrap()
        .outcome;
    assert_eq!(outcome, sdk::workflow::Outcome::Completed(text("a#1")));
    assert_eq!(
        rig.notes(),
        ["the run's telemetry was dropped: the collector is down"]
    );
}

#[test]
fn a_call_that_errs_files_its_run_span_with_the_error() {
    let (rig, tracer) = traced();
    let steps = Oracle::echo();
    let error = rig.run(&steps).resume("nobody").unwrap_err();
    let spans = tracer.spans();
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].error.as_deref(), Some(error.as_str()));
    assert_eq!(
        spans[0].work,
        Work::Run {
            call: "resume".to_string(),
            outcome: "error".to_string()
        }
    );
}

#[test]
fn a_step_call_carries_the_trace_and_span_of_its_attempt_so_the_step_files_under_it() {
    let (rig, tracer) = traced();
    let steps = Oracle::echo();
    begin(&rig.run(&steps), "parent", Value::Null).unwrap();
    let spans = tracer.spans();
    for call in steps.calls() {
        let attempt = spans
            .iter()
            .find(|span| matches!(&span.work, Work::Step { key, .. } if *key == call.key))
            .unwrap();
        assert_eq!(
            (call.trace.as_str(), call.span.as_str()),
            (attempt.trace.as_str(), attempt.id.as_str())
        );
    }
}

#[test]
fn a_step_call_carries_no_span_when_telemetry_is_off() {
    let rig = Rig::new(vec![workflow("line").step("a").build()]);
    let steps = Oracle::echo();
    begin(&rig.run(&steps), "line", Value::Null).unwrap();
    let call = &steps.calls()[0];
    assert_eq!((call.trace.as_str(), call.span.as_str()), ("", ""));
}
