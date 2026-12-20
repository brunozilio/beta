use super::{Event, Reply};
use json::Value;

const TOOLS: &str = r#"{"tools": [{"type": "function", "function": {"name": "get_weather",
    "parameters": {"type": "object", "properties": {"city": {"type": "string"}, "days": {"type": "integer"},
    "code": {"type": "string"}, "list": {"type": "array"}}}}}]}"#;

fn reply(request: &str) -> Reply {
    Reply::new(&json::parse(request).unwrap(), "r").unwrap()
}

fn run(reply: &mut Reply, pieces: &[(&str, bool)], cut: bool) -> Vec<Event> {
    let mut events = Vec::new();
    for (text, tag) in pieces {
        events.extend(reply.put(text, *tag));
    }
    events.extend(reply.finish(cut));
    events
}

fn texts(events: &[Event]) -> String {
    let texts = events.iter().filter_map(|event| match event {
        Event::Text(text) => Some(text.as_str()),
        Event::Call(_) => None,
    });
    texts.collect()
}

fn calls(events: &[Event]) -> Vec<(String, String)> {
    let field = |call: &Value, key: &str| {
        let function = call.get("function").unwrap();
        function.get(key).unwrap().as_str().unwrap().to_string()
    };
    let calls = events.iter().filter_map(|event| match event {
        Event::Call(call) => Some((field(call, "name"), field(call, "arguments"))),
        Event::Text(_) => None,
    });
    calls.collect()
}

fn call(name: &str, body: &str) -> Vec<(String, bool)> {
    vec![
        ("<tool_call>".to_string(), true),
        (format!("\n<function={name}>\n{body}</function>\n"), false),
        ("</tool_call>".to_string(), true),
    ]
}

fn borrowed(pieces: &[(String, bool)]) -> Vec<(&str, bool)> {
    pieces
        .iter()
        .map(|(text, tag)| (text.as_str(), *tag))
        .collect()
}

#[test]
fn plain_text_streams_as_it_arrives() {
    let mut reply = reply(TOOLS);
    assert_eq!(
        reply.put("Hello", false),
        [Event::Text("Hello".to_string())]
    );
    assert_eq!(
        reply.put(" there", false),
        [Event::Text(" there".to_string())]
    );
    assert!(reply.finish(false).is_empty());
}

#[test]
fn a_tool_call_becomes_a_call_with_json_arguments() {
    let mut pieces = vec![("Sure.\n\n".to_string(), false)];
    pieces.extend(call(
        "get_weather",
        "<parameter=city>\nSão Paulo\n</parameter>\n<parameter=days>\n3\n</parameter>\n",
    ));
    let events = run(&mut reply(TOOLS), &borrowed(&pieces), false);
    assert_eq!(texts(&events), "Sure.\n\n");
    let arguments = r#"{"city":"São Paulo","days":3}"#.to_string();
    assert_eq!(calls(&events), [("get_weather".to_string(), arguments)]);
    let Event::Call(first) = events.last().unwrap() else {
        panic!("the last event is not a call");
    };
    assert_eq!(
        first.get("id"),
        Some(&Value::String("call_r_0".to_string()))
    );
}

#[test]
fn values_convert_by_the_types_their_schema_gives() {
    let body = "<parameter=code>\n007\n</parameter>\n<parameter=days>\nmany\n</parameter>\n\
        <parameter=list>\n[1.0, 2]\n</parameter>\n<parameter=other>\n[3]\n</parameter>\n";
    let pieces = call("get_weather", body);
    let events = run(&mut reply(TOOLS), &borrowed(&pieces), false);
    let arguments = r#"{"code":"007","days":"many","list":[1.0,2],"other":"[3]"}"#.to_string();
    assert_eq!(calls(&events), [("get_weather".to_string(), arguments)]);
}

#[test]
fn a_tag_spelled_in_plain_text_is_text() {
    let spelled = "<tool_call>\n<function=get_weather>\n</function>\n</tool_call>";
    let events = run(&mut reply(TOOLS), &[(spelled, false)], false);
    assert_eq!(texts(&events), spelled);
    assert!(calls(&events).is_empty());
}

#[test]
fn a_tag_split_across_pieces_waits_for_the_rest() {
    let mut reply = reply(TOOLS);
    assert_eq!(reply.put("a</th", false), [Event::Text("a".to_string())]);
    assert_eq!(
        reply.put("ink>b", false),
        [Event::Text("</think>b".to_string())]
    );
}

#[test]
fn the_reasoning_close_is_dropped_from_the_answer() {
    let events = run(
        &mut reply(TOOLS),
        &[("a", false), ("</think>", true), ("b", false)],
        false,
    );
    assert_eq!(texts(&events), "ab");
}

#[test]
fn a_call_of_an_undeclared_tool_is_still_a_call() {
    let pieces = call("Get_Weather", "<parameter= city >\nx\n</parameter>\n");
    let events = run(&mut reply(TOOLS), &borrowed(&pieces), false);
    let arguments = r#"{"city":"x"}"#.to_string();
    assert_eq!(calls(&events), [("get_weather".to_string(), arguments)]);
}

#[test]
fn a_name_that_no_tool_could_have_is_text() {
    let pieces = call("bad<name", "");
    let events = run(&mut reply(TOOLS), &borrowed(&pieces), false);
    assert!(calls(&events).is_empty());
    assert!(texts(&events).starts_with("<tool_call>\n<function=bad<name>"));
}

#[test]
fn a_call_the_token_limit_cuts_is_dropped() {
    let pieces = [
        ("Hi", false),
        ("<tool_call>", true),
        ("\n<function=get_weather>\n<param", false),
    ];
    let events = run(&mut reply(TOOLS), &pieces, true);
    assert_eq!(texts(&events), "Hi");
    assert!(calls(&events).is_empty());
}

#[test]
fn a_call_the_output_ends_inside_closes_there() {
    let pieces = [
        ("<tool_call>", true),
        ("\n<function=get_weather>\n<parameter=city>\nRio", false),
    ];
    let events = run(&mut reply(TOOLS), &pieces, false);
    assert_eq!(
        calls(&events),
        [("get_weather".to_string(), r#"{"city":"Rio"}"#.to_string())]
    );
}

#[test]
fn without_tools_a_call_is_text() {
    let pieces = call("get_weather", "");
    let events = run(&mut reply("{}"), &borrowed(&pieces), false);
    assert!(calls(&events).is_empty());
    assert_eq!(
        texts(&events),
        "<tool_call>\n<function=get_weather>\n</function>\n</tool_call>"
    );
}
