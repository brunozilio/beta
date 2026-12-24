use super::{Asked, Format, asked};

fn parsed(args: &[&str]) -> Result<Option<Asked>, String> {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    asked(&args)
}

#[test]
fn without_print_there_is_nothing_to_ask_and_its_flags_are_refused() {
    assert_eq!(parsed(&[]), Ok(None));
    assert_eq!(parsed(&["--resume", "17-abc"]), Ok(None));
    let refused = parsed(&["--model", "claude:claude-opus-5-5"]).unwrap_err();
    assert_eq!(refused, "--model works only with -p");
}

#[test]
fn print_alone_runs_the_prompt_in_the_default_mode_and_prints_text() {
    let asked = parsed(&["-p", "Explain this project"]).unwrap().unwrap();
    assert_eq!(
        asked,
        Asked {
            prompt: "Explain this project".to_string(),
            model: None,
            effort: None,
            mode: "default".to_string(),
            format: Format::Text,
            settings: Vec::new(),
            trusting: false,
            agent: None,
            input: Format::Text,
            resume: None,
            by: None,
        }
    );
}

#[test]
fn every_flag_is_read_in_any_order_and_with_an_equals_sign() {
    let asked = parsed(&[
        "--output-format=jsonl",
        "--model",
        "claude:claude-opus-5-5",
        "--print",
        "Responda só: ok",
        "--effort",
        "medium",
        "--permission-mode=bypass",
    ]);
    let asked = asked.unwrap().unwrap();
    assert_eq!(asked.prompt, "Responda só: ok");
    assert_eq!(asked.model.as_deref(), Some("claude:claude-opus-5-5"));
    assert_eq!(asked.effort.as_deref(), Some("medium"));
    assert_eq!(asked.mode, "bypass");
    assert_eq!(asked.format, Format::Jsonl);
}

#[test]
fn a_wrong_value_or_argument_says_what_to_pass() {
    let error = |args: &[&str]| parsed(args).unwrap_err();
    assert!(error(&["-p"]).contains("-p needs a value"));
    assert!(error(&["-p", "  "]).contains("the prompt is empty"));
    assert!(error(&["-p", "x", "--effort", "huge"]).contains("low, medium, high"));
    assert!(error(&["-p", "x", "--output-format", "xml"]).contains("text or jsonl"));
    assert!(error(&["-p", "x", "--verbose"]).contains("unknown argument --verbose"));
    assert!(error(&["-p", "x", "--print", "y"]).contains("--print is given twice"));
}

#[test]
fn settings_repeat_read_json_or_plain_text_and_refuse_unknown_keys() {
    let asked = parsed(&[
        "-p",
        "x",
        "--setting",
        "reminders={\"verify\":false}",
        "--setting=advisor=true",
        "--setting",
        "language=Portuguese",
    ]);
    let settings = asked.unwrap().unwrap().settings;
    let shown: Vec<(&str, String)> = settings
        .iter()
        .map(|(key, value)| (key.as_str(), value.to_json()))
        .collect();
    assert_eq!(
        shown,
        [
            ("reminders", r#"{"verify":false}"#.to_string()),
            ("advisor", "true".to_string()),
            ("language", r#""Portuguese""#.to_string()),
        ]
    );
    let error = |args: &[&str]| parsed(args).unwrap_err();
    let unknown = error(&["-p", "x", "--setting", "colour=red"]);
    assert!(unknown.contains("colour is not a setting") && unknown.contains("reminders"));
    assert!(error(&["-p", "x", "--setting", "advisor"]).contains("key=value"));
    let timed = parsed(&["-p", "x", "--setting", "answer_after=600"]);
    let timed = timed.unwrap().unwrap().settings;
    assert_eq!(
        timed[0],
        ("answer_after".to_string(), json::Value::Number(600.0))
    );
    let twice = error(&[
        "-p",
        "x",
        "--setting",
        "advisor=true",
        "--setting",
        "advisor=false",
    ]);
    assert!(twice.contains("--setting advisor is given twice"));
    assert!(error(&["--setting", "advisor=true"]).contains("works only with -p"));
}

#[test]
fn the_workspace_is_trusted_only_when_the_flag_says_so() {
    let trusting = |args: &[&str]| parsed(args).unwrap().unwrap().trusting;
    assert!(!trusting(&["-p", "x"]));
    assert!(trusting(&["-p", "x", "--trust-workspace"]));
    assert!(trusting(&[
        "--trust-workspace",
        "-p",
        "x",
        "--effort",
        "low"
    ]));
    assert!(trusting(&["-p", "x", "--trust-workspace=true"]));
    assert!(!trusting(&["-p", "x", "--trust-workspace=false"]));
    let error = |args: &[&str]| parsed(args).unwrap_err();
    assert!(error(&["-p", "x", "--trust-workspace=yes"]).contains("true or false"));
    assert!(error(&["--trust-workspace"]).contains("works only with -p"));
}

#[test]
fn an_agent_is_named_for_the_prompt_only_with_print() {
    let asked = parsed(&["-p", "Review it", "--agent", "reviewer"])
        .unwrap()
        .unwrap();
    assert_eq!(asked.agent.as_deref(), Some("reviewer"));
    assert!(parsed(&["--agent", "reviewer"]).is_err());
}

#[test]
fn jsonl_input_keeps_the_session_talking_and_needs_jsonl_output() {
    let asked = parsed(&[
        "-p",
        "Go",
        "--output-format",
        "jsonl",
        "--input-format",
        "jsonl",
    ])
    .unwrap()
    .unwrap();
    assert_eq!(asked.input, Format::Jsonl);
    let refused = parsed(&["-p", "Go", "--input-format", "jsonl"]).unwrap_err();
    assert_eq!(refused, "--input-format jsonl needs --output-format jsonl");
    let refused = parsed(&["-p", "Go", "--input-format", "xml"]).unwrap_err();
    assert_eq!(refused, "--input-format takes text or jsonl (not xml)");
}

#[test]
fn print_resumes_a_saved_conversation_by_its_id() {
    let asked = parsed(&["-p", "Go on", "--resume", "17-abc"])
        .unwrap()
        .unwrap();
    assert_eq!(asked.resume.as_deref(), Some("17-abc"));
    assert_eq!(asked.input, Format::Text);
}

#[test]
fn input_format_alone_is_refused_without_print() {
    let refused = parsed(&["--input-format", "jsonl"]).unwrap_err();
    assert_eq!(refused, "--input-format works only with -p");
}
