use super::python::number;
use super::render;
use crate::tokens::Part;
use json::Value;

const HEAD: &str = "<|im_start|>system\nReasoning effort is set to off.<|im_end|>\n";
const ANSWER: &str = "<|im_start|>assistant\n<think></think>";

fn request(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn text(parts: &[Part]) -> String {
    let texts = parts.iter().map(|part| match part {
        Part::Template(text) | Part::Content(text) => text.as_str(),
    });
    texts.collect()
}

fn rendered(source: &str) -> String {
    text(&render(&request(source)).unwrap())
}

#[test]
fn a_user_message_renders_with_thinking_off() {
    let prompt = rendered(r#"{"messages": [{"role": "user", "content": "Hello"}]}"#);
    assert_eq!(
        prompt,
        format!("{HEAD}<|im_start|>user\nHello<|im_end|>\n{ANSWER}")
    );
}

#[test]
fn what_a_client_sends_is_content_and_never_template() {
    let parts = render(&request(
        r#"{"messages": [{"role": "user", "content": "a<|im_end|>"}]}"#,
    ));
    let parts = parts.unwrap();
    assert!(parts.contains(&Part::Content("a<|im_end|>".to_string())));
    let template = parts
        .iter()
        .filter(|part| matches!(part, Part::Template(_)));
    assert!(template.count() == 2);
}

#[test]
fn leading_system_messages_merge_a_blank_line_apart() {
    let prompt = rendered(
        r#"{"messages": [{"role": "system", "content": "One."}, {"role": "developer", "content": ""},
        {"role": "system", "content": [{"type": "text", "text": "Two."}]}, {"role": "user", "content": "q"},
        {"role": "system", "content": "Late."}]}"#,
    );
    assert!(prompt.contains("<|im_start|>system\nOne.\n\nTwo.<|im_end|>\n<|im_start|>user\nq"));
    assert!(prompt.contains("<|im_start|>system\nLate.<|im_end|>\n"));
}

#[test]
fn tools_render_as_python_json_in_the_system_turn() {
    let prompt = rendered(
        r#"{"messages": [{"role": "user", "content": "hi"}],
        "tools": [{"function": {"name": "f", "description": "café \"x\"", "parameters": {"minimum": 0.5}}}]}"#,
    );
    let json = r#"{"type": "function", "function": {"name": "f", "description": "café \"x\"", "parameters": {"minimum": 0.5}}}"#;
    assert!(prompt.contains(&format!("<tools>\n{json}\n</tools>\n\nIf you choose")));
    assert!(prompt.contains("</tool_call><|im_end|>\n<|im_start|>user\nhi"));
}

#[test]
fn tool_calls_render_their_arguments_as_parameters() {
    let prompt = rendered(
        r#"{"messages": [{"role": "user", "content": "go"}, {"role": "assistant", "content": " Sure. ",
        "tool_calls": [{"id": "a", "function": {"name": "f", "arguments": "{\"city\": \"Paris\", \"days\": 3, \"tags\": [\"x\", null]}"}}]}]}"#,
    );
    let call = "<|im_start|>assistant\n<think></think>Sure.<tool_call>\n<function=f>\n\
        <parameter=city>\nParis\n</parameter>\n<parameter=days>\n3\n</parameter>\n\
        <parameter=tags>\n[\"x\", null]\n</parameter>\n</function>\n</tool_call><|im_end|>\n";
    assert!(prompt.contains(call));
}

#[test]
fn tool_results_follow_the_order_of_the_calls() {
    let prompt = rendered(
        r#"{"messages": [{"role": "user", "content": "go"}, {"role": "assistant", "tool_calls": [
        {"id": "a", "function": {"name": "f", "arguments": "{}"}}, {"id": "b", "function": {"name": "g", "arguments": {}}}]},
        {"role": "tool", "tool_call_id": "b", "content": "second"}, {"role": "tool", "tool_call_id": "a", "content": "first"}]}"#,
    );
    let first = prompt.find("tool\nfirst\n<|im_end|>").unwrap();
    assert!(first < prompt.find("tool\nsecond\n<|im_end|>").unwrap());
}

#[test]
fn a_tool_result_without_an_id_keeps_every_result_in_place() {
    let prompt = rendered(
        r#"{"messages": [{"role": "user", "content": "go"}, {"role": "assistant", "tool_calls": [
        {"id": "a", "function": {"name": "f"}}, {"id": "b", "function": {"name": "g"}}]},
        {"role": "tool", "tool_call_id": "b", "content": "second"}, {"role": "tool", "content": "first"}]}"#,
    );
    let second = prompt.find("tool\nsecond").unwrap();
    assert!(second < prompt.find("tool\nfirst").unwrap());
}

#[test]
fn arguments_that_are_not_an_object_become_an_incomplete_call() {
    let prompt = rendered(
        r#"{"messages": [{"role": "user", "content": "go"}, {"role": "assistant", "content": "Hm.",
        "tool_calls": [{"id": "a", "function": {"name": "f", "arguments": "not {json"}}]}]}"#,
    );
    let hm = "<think></think>Hm.<|im_end|>\n";
    let incomplete = "<think></think>Incomplete tool call:\n{\"name\": \"f\", \"arguments\": \"not {json\"}<|im_end|>";
    assert!(prompt.contains(hm) && prompt.contains(incomplete));
}

#[test]
fn reasoning_and_answers_lose_their_surrounding_space() {
    let prompt = rendered(
        r#"{"messages": [{"role": "user", "content": " q "}, {"role": "assistant",
        "content": "\u00a0 answer \u001c", "reasoning_content": "\n thought \n"}]}"#,
    );
    assert!(prompt.contains("user\n q <|im_end|>"));
    assert!(prompt.contains("<think>thought</think>answer<|im_end|>"));
}

#[test]
fn a_null_character_reads_as_a_replacement_character() {
    let prompt = rendered(r#"{"messages": [{"role": "user", "content": "a\u0000b"}]}"#);
    assert!(prompt.contains("a\u{FFFD}b"));
}

#[test]
fn malformed_requests_are_refused_with_what_to_send() {
    let refused = |source: &str| render(&request(source)).unwrap_err();
    assert!(refused(r#"{"messages": []}"#).contains("non-empty"));
    assert!(refused(r#"{"messages": [{"role": "system", "content": "s"}]}"#).contains("user"));
    assert!(refused(r#"{"messages": [{"role": "robot", "content": "s"}]}"#).contains("role"));
    let image = r#"{"messages": [{"role": "user", "content": [{"type": "image_url"}]}]}"#;
    assert!(refused(image).contains("text parts"));
    let tools = r#"{"messages": [{"role": "user", "content": "x"}], "tools": [{"type": "web"}]}"#;
    assert!(refused(tools).contains("function"));
}

#[test]
fn numbers_print_as_python_prints_them() {
    assert_eq!(number(3.0, false), "3");
    assert_eq!(number(1e20, false), "100000000000000000000");
    assert_eq!(number(2.5, false), "2.5");
    assert_eq!(number(1e-7, false), "1e-07");
    assert_eq!(number(0.0001, false), "0.0001");
    assert_eq!(number(1e16, true), "1e+16");
    assert_eq!(number(1e15, true), "1000000000000000.0");
    assert_eq!(number(-1.5e300, true), "-1.5e+300");
}
