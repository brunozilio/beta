use super::{into_tools, native_search, output_limit};
use crate::ai_providers::jv::Jv;
use json::Value;
use sdk::{Capabilities, Model};

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap_or(Value::Null)
}

#[test]
fn the_function_tool_is_replaced_by_the_providers_own_and_keeps_its_cache_mark() {
    let mut body = parsed(
        r#"{"tools":[{"name":"Read","input_schema":{}},{"name":"WebSearch","input_schema":{},"cache_control":{"type":"ephemeral"}}]}"#,
    );
    native_search(
        &parsed(r#"{"type":"native_search","name":"web_search"}"#),
        &mut body,
    );
    assert_eq!(
        body.at("tools").as_list()[1].to_json(),
        r#"{"type":"native_search","name":"web_search","cache_control":{"type":"ephemeral"}}"#
    );
    let mut functions =
        parsed(r#"{"tools":[{"type":"function","name":"WebSearch","parameters":{}}]}"#);
    native_search(&parsed(r#"{"type":"web_search"}"#), &mut functions);
    assert_eq!(
        functions.at("tools").to_json(),
        r#"[{"type":"web_search"}]"#
    );
    let mut untouched = parsed(r#"{"tools":[{"name":"WebSearch"}]}"#);
    native_search(&Value::Null, &mut untouched);
    assert_eq!(untouched.at("tools").to_json(), r#"[{"name":"WebSearch"}]"#);
}

#[test]
fn tools_added_in_the_conversation_move_back_to_the_list_in_their_order() {
    let mut body = parsed(
        r#"{"tools":[{"name":"Read"}],"input":[{"type":"message"},{"type":"additional_tools","tools":[{"name":"a"}]},{"type":"function_call_output"},{"type":"additional_tools","tools":[{"name":"b"},{"name":"c"}]}]}"#,
    );
    into_tools(&mut body);
    assert_eq!(
        body.at("tools").to_json(),
        r#"[{"name":"Read"},{"name":"a"},{"name":"b"},{"name":"c"}]"#
    );
    assert_eq!(
        body.at("input").to_json(),
        r#"[{"type":"message"},{"type":"function_call_output"}]"#
    );
    let mut chat = parsed(r#"{"messages":[{"role":"user"}]}"#);
    into_tools(&mut chat);
    assert_eq!(chat.to_json(), r#"{"messages":[{"role":"user"}]}"#);
}

#[test]
fn the_output_limit_is_the_smaller_of_the_declared_and_the_asked() {
    let declared = |most: Option<u64>| {
        let mut model = Model::new("p", "m", "m");
        model.capabilities = Some(Capabilities {
            max_output_tokens: most,
            ..Capabilities::default()
        });
        model
    };
    let asked = parsed(r#"{"max_tokens":64000}"#);
    assert_eq!(output_limit(Some(&declared(Some(32_000))), &asked), 32_000);
    assert_eq!(
        output_limit(Some(&declared(Some(32_000))), &parsed("{}")),
        32_000
    );
    assert_eq!(output_limit(Some(&declared(None)), &asked), 8192);
    assert_eq!(output_limit(None, &asked), 8192);
}
