use super::{Gathered, taken};
use json::Value;
use runtime::held;
use sdk::{Span, Tracer, Work};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Kept(Mutex<Vec<String>>);

impl Tracer for Kept {
    fn record(&self, span: Span) {
        held(&self.0).push(span.id);
    }

    fn export(&self) -> Result<(), String> {
        held(&self.0).push("exported".to_string());
        Ok(())
    }
}

fn given() -> Value {
    json::parse(
        r#"{"trace":"t1","id":"s2","parent":"s1","name":"bucket.read","start_ms":10,"end_ms":20,
            "attributes":{"bucket.path":"a/b"},"events":[{"name":"retry","at_ms":15,"attributes":{}}],"error":null}"#,
    )
    .unwrap()
}

#[test]
fn a_span_from_the_channel_becomes_a_custom_span_of_the_session() {
    let span = taken(&given(), "0001-abc").unwrap();
    assert_eq!((span.trace.as_str(), span.parent.as_str()), ("t1", "s1"));
    assert_eq!(span.conversation, "0001-abc");
    assert_eq!((span.start_ms, span.end_ms), (10, 20));
    let Work::Custom {
        name,
        attributes,
        events,
    } = span.work
    else {
        panic!("a channel's span is custom work");
    };
    assert_eq!(name, "bucket.read");
    assert_eq!(attributes.len(), 1);
    assert_eq!(events[0].name, "retry");
}

#[test]
fn a_span_without_its_ids_is_refused() {
    let refused = taken(&json::parse(r#"{"name":"x"}"#).unwrap(), "").unwrap_err();
    assert!(refused.contains("trace"), "{refused}");
}

#[test]
fn spans_waiting_in_the_inbox_are_recorded_before_the_export() {
    let kept = Kept::default();
    let inbox = Arc::new(Mutex::new(vec![taken(&given(), "c").unwrap()]));
    let gathered = Gathered {
        tracer: &kept,
        inbox: Arc::clone(&inbox),
    };
    gathered.export().unwrap();
    assert_eq!(
        *held(&kept.0),
        vec!["s2".to_string(), "exported".to_string()]
    );
    assert!(held(&inbox).is_empty());
}
