use super::Touches;
use crate::hooks::reminders::testing::{Bed, past};
use crate::tools::lsp::bundle::testing::python;
use crate::tools::lsp::bundle::{Touched, recommend};
use sdk::Reminder;

#[test]
fn a_file_tool_of_any_agent_marks_its_language_and_tells_the_model_nothing() {
    let bed = Bed::default();
    let touches = Touches {
        touched: Touched::default(),
        bundles: vec![python()],
    };
    let ctx = bed.ctx();
    let quiet = [
        past("Bash", r#"{"command":"cat a.py"}"#, true),
        past("Read", r#"{"file_path":"a.py"}"#, false),
        past("Read", r#"{"file_path":"README.md"}"#, true),
    ];
    for each in &quiet {
        assert_eq!(touches.after(&ctx, each, true), None);
    }
    let none = recommend(
        &touches.touched,
        &touches.bundles,
        &json::Value::Null,
        ("/home", &bed.disk),
    );
    assert!(none.is_none());
    let read = past("Edit", r#"{"file_path":"src/tool.PYI"}"#, true);
    assert_eq!(touches.after(&ctx, &read, false), None);
    let offer = recommend(
        &touches.touched,
        &touches.bundles,
        &json::Value::Null,
        ("/home", &bed.disk),
    );
    assert_eq!(offer.map(|offer| offer.extension), Some(".pyi".to_string()));
    assert!(bed.screen.notes().is_empty());
}
