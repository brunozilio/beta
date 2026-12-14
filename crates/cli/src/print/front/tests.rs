use super::{Format, Printer, object, text};
use sdk::{Front, Show};

fn lines(printer: &Printer<Vec<u8>>) -> Vec<String> {
    let printed = printer.held();
    let all = String::from_utf8_lossy(&printed.out).into_owned();
    all.lines().map(str::to_string).collect()
}

fn played(format: Format) -> Printer<Vec<u8>> {
    let printer = Printer::new(Vec::new(), format);
    let args = object(vec![("path", text("notes.md"))]);
    printer.show(&Show::Text("I will "));
    printer.show(&Show::Text("read it."));
    printer.show(&Show::Usage {
        input: 9,
        output: 3,
    });
    printer.show(&Show::Call {
        id: "c1",
        name: "Read",
        args: &args,
        preview: None,
    });
    printer.show(&Show::Result {
        id: "c1",
        name: "Read",
        ok: true,
        text: "Notes",
        preview: None,
    });
    printer.show(&Show::AgentStep {
        id: "explore-1",
        label: "Look",
        tool: "Grep",
        step: "grep x",
        tokens: 0,
    });
    printer.show(&Show::Text("Done."));
    printer.finish("Done.", object(vec![("type", text("result"))]));
    printer
}

#[test]
fn jsonl_prints_each_event_as_it_happens_and_the_result_last() {
    let printer = played(Format::Jsonl);
    assert_eq!(
        lines(&printer),
        vec![
            r#"{"type":"text","text":"I will read it."}"#,
            r#"{"type":"tool_use","name":"Read","input":{"path":"notes.md"}}"#,
            r##"{"type":"tool_result","name":"Read","ok":true,"text":"Notes"}"##,
            r#"{"type":"text","text":"Done."}"#,
            r#"{"type":"result"}"#,
        ]
    );
}

#[test]
fn text_prints_only_the_final_answer() {
    assert_eq!(lines(&played(Format::Text)), vec!["Done."]);
}

#[test]
fn tools_are_counted_for_the_main_agent_and_its_subagents_and_no_one_is_there_to_answer() {
    let printer = played(Format::Text);
    let counted = vec![("Read".to_string(), 1), ("Grep".to_string(), 1)];
    assert_eq!(printer.tools(), counted);
    assert!(!printer.attended() && printer.ask(&[]).is_none());
}

fn answered(terminal: bool, answer: &str) -> Vec<u8> {
    let mut printer = Printer::new(Vec::new(), Format::Text);
    printer.terminal = terminal;
    printer.finish(answer, object(vec![("type", text("result"))]));
    printer.held().out.clone()
}

#[test]
fn an_answer_printed_to_a_terminal_shows_its_escapes_instead_of_running_them() {
    let shown = answered(true, "ok\x1b]52;c;ZXZpbA==\x07\x1b[?2004l\rend");
    assert_eq!(
        String::from_utf8_lossy(&shown),
        "ok␛]52;c;ZXZpbA==␇␛[?2004l␍end\n"
    );
}

#[test]
fn an_answer_printed_to_a_pipe_or_a_file_is_left_byte_exact() {
    let shown = answered(false, "ok\x1b]52;c;ZXZpbA==\x07\tend");
    assert_eq!(shown, b"ok\x1b]52;c;ZXZpbA==\x07\tend\n");
}
