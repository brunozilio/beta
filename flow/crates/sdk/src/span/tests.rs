use super::*;
use std::sync::Mutex;

#[derive(Default)]
struct Kept(Mutex<Vec<Span>>);

impl Tracer for Kept {
    fn record(&self, span: Span) {
        self.0.lock().unwrap().push(span);
    }

    fn export(&self) -> Result<(), String> {
        Ok(())
    }
}

fn span(trace: &str, parent: &str) -> Span {
    Span {
        trace: trace.to_string(),
        id: "s2".to_string(),
        parent: parent.to_string(),
        run: "r1".to_string(),
        workflow: "w".to_string(),
        version: 1,
        work: Work::Custom {
            name: "rate".to_string(),
            attributes: Vec::new(),
        },
        marks: Vec::new(),
        start_ms: 1,
        end_ms: 2,
        error: None,
    }
}

#[test]
fn a_span_recorded_through_a_reference_lands_under_it() {
    let kept = Kept::default();
    let reference = SpanRef {
        trace: "t1",
        id: "s1",
        tracer: Some(&kept),
    };
    reference.record(span("", ""));
    reference.record(span("t9", "s9"));
    let spans = kept.0.lock().unwrap();
    assert_eq!(
        (spans[0].trace.as_str(), spans[0].parent.as_str()),
        ("t1", "s1")
    );
    assert_eq!(
        (spans[1].trace.as_str(), spans[1].parent.as_str()),
        ("t9", "s9")
    );
}

#[test]
fn a_reference_without_a_tracer_drops_the_span() {
    SpanRef::default().record(span("", ""));
}
