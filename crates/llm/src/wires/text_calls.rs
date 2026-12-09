use super::Step;
use super::chat::{self, partial_tag};
use super::common::sse_data;
use crate::jv::{Jv, Jx, parse};
use crate::obj;
use json::Value;
use sdk::{Event, Frame, Turn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Think,
    Call,
    Function,
}

struct Region {
    open: &'static str,
    close: &'static str,
    kind: Kind,
}

const REGIONS: [Region; 3] = [
    Region {
        open: "<think>",
        close: "</think>",
        kind: Kind::Think,
    },
    Region {
        open: "<tool_call>",
        close: "</tool_call>",
        kind: Kind::Call,
    },
    Region {
        open: "<function=",
        close: "</function>",
        kind: Kind::Function,
    },
];

const FIRST: u64 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub name: String,
    pub arguments: String,
}

pub type Kinds = Vec<(String, Vec<(String, String)>)>;

#[derive(Default)]
pub struct Scan {
    pub kinds: Kinds,
    pub found: Vec<Call>,
    count: u64,
    held: String,
    body: String,
    region: Option<Kind>,
}

impl Scan {
    pub fn new(kinds: Kinds) -> Self {
        Scan {
            kinds,
            ..Scan::default()
        }
    }

    fn kind_of(&self, name: &str, parameter: &str) -> Option<&str> {
        self.kinds
            .iter()
            .find(|(known, _)| known == name)
            .and_then(|(_, each)| each.iter().find(|(key, _)| key == parameter))
            .map(|(_, kind)| kind.as_str())
    }
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let start = text.find(open)?;
    let from = start + open.len();
    let end = text[from..].find(close)? + from;
    Some((&text[from..end], &text[end + close.len()..]))
}

fn unwrapped(value: &str) -> &str {
    let value = value.strip_prefix('\n').unwrap_or(value);
    value.strip_suffix('\n').unwrap_or(value)
}

fn xml_call(body: &str, scan: &Scan) -> Option<Call> {
    let (named, mut rest) = between(body, "<function=", ">")?;
    let name = named.trim();
    let mut values: Vec<(String, Value)> = Vec::new();
    while let Some((key, after)) = between(rest, "<parameter=", ">") {
        let end = ["</parameter>", "</function>"]
            .iter()
            .filter_map(|close| after.find(close))
            .min()
            .unwrap_or(after.len());
        let raw = unwrapped(&after[..end]);
        let parameter = key.trim();
        let parsed = if scan.kind_of(name, parameter) == Some("string") {
            None
        } else {
            parse(raw)
        };
        let value = parsed.unwrap_or_else(|| raw.jx());
        match values.iter_mut().find(|(known, _)| known == parameter) {
            Some(found) => found.1 = value,
            None => values.push((parameter.to_string(), value)),
        }
        rest = &after[end..];
    }
    Some(Call {
        name: name.to_string(),
        arguments: Value::Object(values).to_json(),
    })
}

fn json_call(body: &str) -> Option<Call> {
    let value = parse(body.trim())?;
    if !value.is_object() {
        return None;
    }
    let name = value.at("name").as_str()?.to_string();
    let given = match value.at("arguments") {
        Value::Null => value.at("parameters"),
        found => found,
    };
    let shown = match given {
        Value::String(text) => text.clone(),
        Value::Null => "{}".to_string(),
        other => other.to_json(),
    };
    Some(Call {
        name,
        arguments: shown,
    })
}

pub fn parsed_call(body: &str, scan: &Scan) -> Option<Call> {
    if body.trim().starts_with('{') {
        json_call(body)
    } else {
        xml_call(body, scan)
    }
}

pub fn kinds_of(turn: &Turn) -> Kinds {
    turn.tools
        .iter()
        .map(|tool| {
            let properties = tool.schema.at("properties").as_object().unwrap_or_default();
            let each = properties
                .iter()
                .map(|(key, value)| (key.clone(), value.text("type").to_string()))
                .collect();
            (tool.name.clone(), each)
        })
        .collect()
}

fn opened(rest: &str) -> Option<(usize, &'static Region)> {
    REGIONS
        .iter()
        .filter_map(|region| rest.find(region.open).map(|at| (at, region)))
        .min_by_key(|(at, _)| *at)
}

fn region_of(kind: Kind) -> &'static Region {
    REGIONS
        .iter()
        .find(|each| each.kind == kind)
        .unwrap_or(&REGIONS[0])
}

fn finish_call(scan: &mut Scan, region: &Region, body: &str) {
    let whole = if region.kind == Kind::Function {
        format!("<function={body}</function>")
    } else {
        body.to_string()
    };
    if let Some(call) = parsed_call(&whole, scan) {
        scan.found.push(call);
    }
}

pub fn split(scan: &mut Scan, piece: &str) -> String {
    let mut rest = format!("{}{piece}", scan.held);
    let mut shown = String::new();
    loop {
        let Some(kind) = scan.region else {
            if let Some((at, region)) = opened(&rest) {
                shown.push_str(&rest[..at]);
                rest = rest[at + region.open.len()..].to_string();
                scan.region = Some(region.kind);
                scan.body.clear();
                if region.kind == Kind::Think {
                    shown.push_str(region.open);
                }
                continue;
            }
            let keep = REGIONS
                .iter()
                .map(|each| partial_tag(&rest, each.open))
                .max()
                .unwrap_or(0);
            scan.held = rest[rest.len() - keep..].to_string();
            shown.push_str(&rest[..rest.len() - keep]);
            return shown;
        };
        let region = region_of(kind);
        let Some(at) = rest.find(region.close) else {
            let keep = partial_tag(&rest, region.close);
            let now = &rest[..rest.len() - keep];
            if kind == Kind::Think {
                shown.push_str(now);
            } else {
                scan.body.push_str(now);
            }
            scan.held = rest[rest.len() - keep..].to_string();
            return shown;
        };
        if kind == Kind::Think {
            shown.push_str(&rest[..at]);
            shown.push_str(region.close);
        } else {
            let whole = format!("{}{}", scan.body, &rest[..at]);
            finish_call(scan, region, &whole);
        }
        rest = rest[at + region.close.len()..].to_string();
        scan.region = None;
        scan.body.clear();
    }
}

pub fn flush(scan: &mut Scan) -> String {
    let held = std::mem::take(&mut scan.held);
    let Some(kind) = scan.region else {
        return held;
    };
    if kind == Kind::Think {
        return held;
    }
    let whole = format!("{}{held}", scan.body);
    finish_call(scan, region_of(kind), &whole);
    scan.region = None;
    scan.body.clear();
    String::new()
}

fn calls(scan: &mut Scan) -> Vec<Value> {
    let found = std::mem::take(&mut scan.found);
    found
        .into_iter()
        .map(|call| {
            scan.count += 1;
            obj! {
                "index" => FIRST + scan.count,
                "id" => "",
                "type" => "function",
                "function" => obj! { "name" => call.name, "arguments" => call.arguments },
            }
        })
        .collect()
}

fn sse(chunk: &Value) -> Frame {
    Frame::Sse {
        event: String::new(),
        data: chunk.to_json(),
    }
}

fn rewritten(scan: &mut Scan, frame: &Frame) -> Frame {
    let Some(mut chunk) = parse(sse_data(frame)).filter(Value::is_object) else {
        return frame.clone();
    };
    let Some(Value::Array(choices)) = chunk.field_mut("choices") else {
        return frame.clone();
    };
    let Some(delta) = choices
        .first_mut()
        .and_then(|first| first.field_mut("delta"))
        .filter(|delta| delta.is_object())
    else {
        return frame.clone();
    };
    let Some(content) = delta.at("content").as_str().map(str::to_string) else {
        return frame.clone();
    };
    delta.set("content", split(scan, &content).jx());
    let found = calls(scan);
    if !found.is_empty() {
        let mut all = delta.list("tool_calls").to_vec();
        all.extend(found);
        delta.set("tool_calls", Value::Array(all));
    }
    sse(&chunk)
}

fn closing(scan: &mut Scan) -> Frame {
    let content = flush(scan);
    let tool_calls = calls(scan);
    sse(&obj! {
        "choices" => vec![obj! { "delta" => obj! { "content" => content, "tool_calls" => tool_calls } }],
    })
}

pub struct Fold {
    chat: chat::Fold,
    scan: Scan,
}

impl Fold {
    pub fn new(seed: String, kinds: Kinds) -> Self {
        Fold {
            chat: chat::Fold::new(seed),
            scan: Scan::new(kinds),
        }
    }

    pub fn over(&self) -> bool {
        self.chat.over
    }
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    if sse_data(frame).trim() != "[DONE]" {
        let next = rewritten(&mut fold.scan, frame);
        return chat::step(&mut fold.chat, &next, out);
    }
    let last = closing(&mut fold.scan);
    chat::step(&mut fold.chat, &last, out)?;
    if !fold.chat.over {
        chat::step(&mut fold.chat, frame, out)?;
    }
    Ok(())
}

pub fn end(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    let last = closing(&mut fold.scan);
    chat::step(&mut fold.chat, &last, out)?;
    if !fold.chat.over {
        chat::end(&mut fold.chat, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Folded, datas, fold, read_tool, turn};
    use super::super::{Fold as WireFold, Wire, frame_with};
    use super::{Call, Scan, flush, kinds_of, parsed_call, split};
    use json::Value;
    use sdk::{Block, State, StopReason, ToolSpec, Turn};

    fn call(name: &str, arguments: &str) -> Call {
        Call {
            name: name.to_string(),
            arguments: arguments.to_string(),
        }
    }

    #[test]
    fn a_json_call_and_an_xml_call_split_across_pieces_become_calls_and_the_rest_stays_text() {
        let mut scan = Scan::new(vec![(
            "Run".to_string(),
            vec![
                ("command".to_string(), "string".to_string()),
                ("times".to_string(), "integer".to_string()),
            ],
        )]);
        let pieces = [
            "Sure.<tool",
            r#"_call>{"name": "Run", "arguments": {"command": "ls"}}</tool_call> then"#,
            "<function=Run><parameter=command>\n42\n</parameter><parameter=times>3</parameter></function>",
            "<think>a <tool_call> inside</think>done",
        ];
        let shown: String = pieces.iter().map(|piece| split(&mut scan, piece)).collect();
        assert_eq!(
            shown + &flush(&mut scan),
            "Sure. then<think>a <tool_call> inside</think>done"
        );
        assert_eq!(
            scan.found,
            vec![
                call("Run", r#"{"command":"ls"}"#),
                call("Run", r#"{"command":"42","times":3}"#)
            ]
        );
    }

    #[test]
    fn a_call_cut_off_by_the_end_is_still_read_and_a_body_that_is_no_call_is_dropped() {
        let mut scan = Scan::default();
        let shown = split(&mut scan, r#"<tool_call>{"name":"Run","arguments":"{}"}"#);
        assert_eq!(shown + &flush(&mut scan), "");
        assert_eq!(scan.found, vec![call("Run", "{}")]);
        assert_eq!(parsed_call("not a call", &Scan::default()), None);
        assert_eq!(
            parsed_call(
                r#"{"name": "Go", "parameters": {"to": 1}}"#,
                &Scan::default()
            ),
            Some(call("Go", r#"{"to":1}"#))
        );
    }

    #[test]
    fn the_turns_text_without_markers_passes_through_untouched_and_its_tools_name_their_kinds() {
        assert!(kinds_of(&turn()).is_empty());
        let tool = ToolSpec {
            name: "Read".to_string(),
            description: String::new(),
            schema: json::parse(
                r#"{"type":"object","properties":{"path":{"type":"string"},"limit":{"type":"number"}}}"#,
            )
            .unwrap_or(Value::Null),
        };
        let asked = Turn {
            tools: vec![tool],
            ..turn()
        };
        assert_eq!(
            kinds_of(&asked),
            vec![(
                "Read".to_string(),
                vec![
                    ("path".to_string(), "string".to_string()),
                    ("limit".to_string(), "number".to_string())
                ]
            )]
        );
        let mut scan = Scan::default();
        assert_eq!(split(&mut scan, "plain <b> text"), "plain <b> text");
        assert_eq!(flush(&mut scan), "");
        assert!(read_tool().name == "Read");
    }

    fn chunk(delta: &str, finish: &str) -> String {
        format!(r#"{{"choices":[{{"index":0,"delta":{delta},"finish_reason":{finish}}}]}}"#)
    }

    fn answer() -> Vec<String> {
        let piece = |content: &str| {
            chunk(
                &Value::Object(vec![(
                    "content".to_string(),
                    Value::String(content.to_string()),
                )])
                .to_json(),
                "null",
            )
        };
        let mut lines: Vec<String> = [
            "<think>look",
            " first</think>Reading.",
            "<tool_",
            "call>\n<function=Read>\n<parameter=path>\na.txt\n</parameter>\n<parameter=limit>\n5\n</param",
            "eter>\n</function>\n</tool_call>",
        ]
        .iter()
        .map(|content| piece(content))
        .collect();
        lines.push(chunk("{}", r#""stop""#));
        lines.push(
            r#"{"choices":[],"usage":{"prompt_tokens":7,"completion_tokens":3}}"#.to_string(),
        );
        lines.push("[DONE]".to_string());
        lines
    }

    fn folded(batch: usize) -> Folded {
        let tool = ToolSpec {
            name: "Read".to_string(),
            description: "Read a file".to_string(),
            schema: json::parse(
                r#"{"type":"object","properties":{"path":{"type":"string"},"limit":{"type":"number"}}}"#,
            )
            .unwrap_or(Value::Null),
        };
        let asked = Turn {
            tools: vec![tool],
            ..turn()
        };
        let lines = answer();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let frames = datas(&refs);
        let mut state = State::new(WireFold::for_turn(
            Wire::TextCalls,
            None,
            "seed".to_string(),
            &asked,
        ));
        let mut out = Folded::new();
        let mut open = false;
        for each in frames.chunks(batch) {
            if out.done || out.error.is_some() {
                break;
            }
            let events = frame_with(&mut state, each, false).unwrap_or_default();
            fold(events, &mut out, &mut open);
        }
        out
    }

    fn tool_use_of(block: &Block) -> (String, String) {
        match block {
            Block::ToolUse { name, input, .. } => (name.clone(), input.to_json()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_local_model_that_writes_its_calls_in_the_text_answers_with_thinking_text_and_a_tool_use() {
        for batch in [1, 100] {
            let out = folded(batch);
            assert!(out.error.is_none() && out.done, "{:?}", out.error);
            assert_eq!(out.blocks.len(), 3);
            assert_eq!(out.kind(true), "look first");
            assert_eq!(out.kind(false), "Reading.");
            assert_eq!(
                tool_use_of(&out.blocks[2]),
                (
                    "Read".to_string(),
                    r#"{"path":"a.txt","limit":5}"#.to_string()
                )
            );
            assert_eq!(out.stop, StopReason::ToolUse);
            assert_eq!((out.usage.input, out.usage.output), (7, 3));
        }
    }
}
