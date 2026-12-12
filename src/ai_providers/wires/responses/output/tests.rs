use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::Wire;
use crate::ai_providers::wires::responses::ORIGIN;
use crate::ai_providers::wires::testing::{Delta, both, datas};
use sdk::Block;

#[test]
fn a_web_search_call_is_kept_whole_and_shown_as_a_search() {
    let folded = both(
        Wire::Responses,
        &datas(&[
            r#"{"type":"response.output_item.done","item":{"type":"web_search_call","id":"ws_1","status":"completed","action":{"type":"search","query":"rust 2026"}}}"#,
            r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":3,"output_tokens":2}}}"#,
        ]),
    );
    assert!(
        matches!(&folded.blocks[0], Block::Native { origin, item } if origin == ORIGIN && item.text("id") == "ws_1")
    );
    assert_eq!(folded.usage.searches, 1);
    assert_eq!(
        folded.deltas,
        vec![
            Delta::Searching("ws_1".into(), "rust 2026".into()),
            Delta::Searched("ws_1".into(), "completed".into())
        ]
    );
}
