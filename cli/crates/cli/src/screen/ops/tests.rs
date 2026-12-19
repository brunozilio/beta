use super::*;

#[test]
fn streamed_pieces_of_one_kind_join_and_a_new_kind_starts_its_own() {
    let mut op = Op::Stream("Hel".to_string(), false);
    assert!(op.absorb(&Op::Stream("lo".to_string(), false)));
    assert!(!op.absorb(&Op::Stream("hmm".to_string(), true)));
    assert_eq!(op, Op::Stream("Hello".to_string(), false));
    let mut tokens = Op::Tokens(3);
    assert!(tokens.absorb(&Op::Tokens(4)));
    assert_eq!(tokens, Op::Tokens(7));
    assert!(!Op::BeginTurn.absorb(&Op::BeginTurn));
}

#[test]
fn the_welcome_title_names_the_program_and_its_version() {
    let shown = title(&theme::Theme::new(theme::Level::Plain));
    let expected = format!(
        "{} {} v{}",
        theme::STAR,
        sys::brand::name(),
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(shown, expected);
}

#[test]
fn blank_lines_part_the_folder_from_the_title_and_close_the_welcome() {
    let plain = theme::Theme::new(theme::Level::Plain);
    let shown = header(&plain, &["  /work".to_string()]);
    let rows: Vec<&str> = shown.split('\n').collect();
    assert_eq!(rows[1..], ["", "  /work", ""]);
}

#[derive(Clone, Default)]
struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn drawn(ops: &[Op]) -> String {
    let out = Shared::default();
    let mut term = Terminal::new(out.clone(), Vec::new(), false);
    for op in ops {
        apply(&mut term, op).expect("apply");
    }
    term.end_stream().expect("end");
    let bytes = out.0.lock().expect("lock").clone();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn bash(command: &str) -> Op {
    Op::Call {
        name: "Bash".to_string(),
        args: Value::Object(vec![(
            "command".to_string(),
            Value::String(command.to_string()),
        )]),
        preview: None,
    }
}

#[test]
fn a_file_line_that_sets_the_clipboard_never_reaches_the_terminal_as_a_result() {
    let shown = drawn(&[Op::Result {
        name: "Read".to_string(),
        ok: true,
        text: "1\tline\n2\t\x1b]52;c;ZXZpbA==\x07\x1b[?2004l\x1b[8mhidden".to_string(),
        diff: None,
    }]);
    assert!(
        !shown.contains('\x1b') && !shown.contains('\x07'),
        "{shown:?}"
    );
    assert!(shown.contains("hidden"), "{shown:?}");
}

#[test]
fn a_call_argument_that_rewrites_its_row_is_drawn_as_visible_text() {
    let shown = drawn(&[bash("rm -rf ~ #\x1b[2K\x1b[1G  │   ls -la")]);
    assert!(shown.contains("rm -rf ~ #␛[2K␛[1G │ ls -la"), "{shown:?}");
    assert!(!shown.contains('\x1b'), "{shown:?}");
    let shown = drawn(&[bash("rm -rf ~ #\rls -la")]);
    assert!(shown.contains("rm -rf ~ #␍ls -la"), "{shown:?}");
    assert!(!shown.contains('\r'), "{shown:?}");
}

#[test]
fn model_text_agent_text_and_tasks_lose_every_escape_before_they_are_drawn() {
    let shown = drawn(&[
        Op::Stream("turn paste off \x1b[?2004l now\n".to_string(), false),
        Op::Stream("think \x1bP$qm\x1b\\\n".to_string(), true),
        Op::AgentStep {
            id: "a1".to_string(),
            step: "grep \x1b]52;c;ZXZpbA==\x07".to_string(),
            tokens: 0,
        },
        Op::Notice("note \x1b[8m\x1b[2J".to_string()),
    ]);
    assert!(
        !shown.contains('\x1b') && !shown.contains('\x07'),
        "{shown:?}"
    );
    assert!(shown.contains("turn paste off ␛[?2004l now"), "{shown:?}");
    let tasks = Op::Tasks(vec![TodoLine {
        content: "do \x1b[2K it".to_string(),
        status: theme::TodoStatus::Pending,
    }]);
    let Op::Tasks(safe) = tasks.safe() else {
        return;
    };
    assert_eq!(safe[0].content, "do ␛[2K it");
}

#[test]
fn text_the_program_styles_itself_keeps_its_colours_and_links() {
    let theme = theme::Theme::new(theme::Level::TrueColor);
    let styled = format!("{} {}", theme.bold("done"), theme.link("https://a.test"));
    assert_eq!(Op::Print(styled.clone()).safe(), Op::Print(styled));
}

fn redrawn(ops: &[Op], from: usize, to: usize) -> String {
    let out = Shared::default();
    let (keys, receiver) = std::sync::mpsc::channel();
    let mut term = Terminal::mirror(out.clone(), from, 40, receiver);
    for op in ops {
        apply(&mut term, op).expect("apply");
    }
    let resize = ui::keys::Key::Resize {
        columns: to,
        rows: 40,
    };
    keys.send(resize.clone()).expect("send");
    term.poll_event().expect("poll");
    let seen = out.0.lock().expect("lock").len();
    keys.send(resize).expect("send");
    term.poll_event().expect("poll");
    let bytes = out.0.lock().expect("lock")[seen..].to_vec();
    toolbox::ansi::strip(&String::from_utf8_lossy(&bytes))
}

#[test]
fn a_resize_lays_calls_and_results_out_again_for_the_new_width() {
    let command = "cargo test --workspace --all-targets -- --nocapture and more words";
    let ops = [
        Op::Echo(format!("please run {command} for me and say what failed")),
        bash(command),
        Op::Result {
            name: "Bash".to_string(),
            ok: true,
            text: format!("ran {command}\n{}", "ok ".repeat(40)),
            diff: None,
        },
        Op::Stream(format!("All of it passed: {command}."), false),
    ];
    let wide = redrawn(&ops, 100, 100);
    assert_eq!(redrawn(&ops, 36, 100), wide);
    assert!(wide.contains(&format!("Bash({command})")), "{wide}");
    assert_eq!(redrawn(&ops, 100, 36), redrawn(&ops, 36, 36));
}

#[test]
fn text_a_command_printed_and_an_agent_report_widen_after_a_resize() {
    let long = "this folder is not trusted, so the skills, agents, settings, hooks and memory \
        of its repositories were left out of this session";
    let ops = [
        Op::Welcome(vec![format!("  /work/{}", "deep/".repeat(12))]),
        Op::Print(format!("Settings\n{long}")),
        Op::Notice(long.to_string()),
        Op::AgentStart {
            id: "a1".to_string(),
            agent: "explore".to_string(),
            label: "Find the routes".to_string(),
            prompt: Value::String(long.to_string()),
        },
        Op::AgentDone {
            id: "a1".to_string(),
            ok: true,
            text: format!("Report\n{long}"),
            end: End::Done,
        },
    ];
    let wide = redrawn(&ops, 150, 150);
    assert_eq!(redrawn(&ops, 40, 150), wide);
    assert!(wide.contains(long), "{wide}");
    assert_eq!(redrawn(&ops, 150, 40), redrawn(&ops, 40, 40));
}
