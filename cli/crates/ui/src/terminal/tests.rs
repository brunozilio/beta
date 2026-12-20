use super::*;
use crate::board::Job;
use crate::clipboard;
use crate::theme::{self, Level, TodoStatus};
use std::time::Instant;

fn menu() -> Vec<MenuEntry> {
    ["help", "hello", "exit"]
        .iter()
        .map(|name| MenuEntry {
            name: name.to_string(),
            description: format!("{name} desc"),
        })
        .collect()
}

fn quiet() -> Terminal<Vec<u8>> {
    Terminal::new(Vec::new(), menu(), false)
}

fn type_text(term: &mut Terminal<Vec<u8>>, text: &str) {
    for c in text.chars() {
        term.on_key(Key::Text(c.to_string()));
    }
}

fn output(term: &Terminal<Vec<u8>>) -> String {
    String::from_utf8_lossy(&term.out).into_owned()
}

fn busy(term: &mut Terminal<Vec<u8>>, label: &str) {
    term.turn = Some(Turn {
        started: Instant::now(),
        label: label.to_string(),
        tokens: 0,
        verb: "Working",
    });
}

#[test]
fn typed_text_is_submitted_on_enter_and_cleared() {
    let mut term = quiet();
    type_text(&mut term, "hi");
    assert_eq!(term.on_key(Key::Enter), Some(Event::Line("hi".to_string())));
    assert_eq!(term.line, Line::default());
}

#[test]
fn a_backslash_before_enter_breaks_the_line_instead_of_sending() {
    let mut term = quiet();
    type_text(&mut term, "first\\");
    assert_eq!(term.on_key(Key::Enter), None);
    type_text(&mut term, "second");
    assert_eq!(term.line.text, "first\nsecond");
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("first\nsecond".to_string()))
    );
}

#[test]
fn enter_on_empty_or_blank_text_keeps_waiting() {
    let mut term = quiet();
    assert_eq!(term.on_key(Key::Enter), None);
    type_text(&mut term, "   ");
    assert_eq!(term.on_key(Key::Enter), None);
}

#[test]
fn typing_a_slash_shows_the_matching_commands() {
    let mut term = quiet();
    type_text(&mut term, "/he");
    let lines = term.frame();
    assert!(lines.iter().any(|line| line.contains("/help")));
    assert!(lines.iter().any(|line| line.contains("/hello")));
    assert!(!lines.iter().any(|line| line.contains("/exit")));
}

#[test]
fn tab_completes_the_selected_command() {
    let mut term = quiet();
    type_text(&mut term, "/he");
    assert_eq!(term.on_key(Key::Tab), None);
    assert_eq!(term.line.text, "/help ");
}

#[test]
fn enter_on_the_menu_runs_the_selected_command() {
    let mut term = quiet();
    type_text(&mut term, "/he");
    term.on_key(Key::Down);
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("/hello".to_string()))
    );
}

#[test]
fn escape_hides_the_menu_until_the_next_edit() {
    let mut term = quiet();
    type_text(&mut term, "/he");
    term.on_key(Key::Escape);
    assert!(!term.frame().iter().any(|line| line.contains("/hello")));
    type_text(&mut term, "l");
    assert!(term.frame().iter().any(|line| line.contains("/hello")));
}

#[test]
fn up_recalls_the_previous_submission() {
    let mut term = quiet();
    type_text(&mut term, "one");
    term.on_key(Key::Enter);
    term.on_key(Key::Up);
    assert_eq!(term.line.text, "one");
    term.on_key(Key::Down);
    assert_eq!(term.line.text, "");
}

#[test]
fn up_in_a_message_of_several_rows_reaches_the_history_only_from_the_first_row() {
    let mut term = quiet();
    type_text(&mut term, "one");
    term.on_key(Key::Enter);
    type_text(&mut term, "first");
    term.on_key(Key::Newline);
    type_text(&mut term, "second");
    term.on_key(Key::Up);
    assert_eq!(term.line.text, "first\nsecond");
    assert_eq!(term.line.cursor, 5);
    term.on_key(Key::Down);
    assert_eq!(term.line.cursor, 11);
    term.on_key(Key::Up);
    term.on_key(Key::Up);
    assert_eq!(term.line.text, "one");
}

#[test]
fn recalled_commands_do_not_trap_the_arrows_in_the_menu() {
    let mut term = quiet();
    type_text(&mut term, "one");
    term.on_key(Key::Enter);
    type_text(&mut term, "/hello");
    term.on_key(Key::Escape);
    term.on_key(Key::Enter);
    term.on_key(Key::Up);
    assert_eq!(term.line.text, "/hello");
    term.on_key(Key::Up);
    assert_eq!(term.line.text, "one");
    term.on_key(Key::Down);
    assert_eq!(term.line.text, "/hello");
    term.on_key(Key::Down);
    assert_eq!(term.line.text, "");
}

#[test]
fn interrupt_while_busy_aborts_and_keeps_the_typed_text() {
    let mut term = quiet();
    busy(&mut term, "Thinking");
    type_text(&mut term, "next");
    assert_eq!(term.on_key(Key::Interrupt), Some(Event::Interrupt));
    assert_eq!(term.line.text, "next");
    assert_eq!(term.on_key(Key::Escape), Some(Event::Interrupt));
}

#[test]
fn a_second_interrupt_while_busy_asks_to_exit_once_the_turn_ends() {
    let mut term = full(60, 12);
    busy(&mut term, "Thinking");
    assert_eq!(term.on_key(Key::Interrupt), Some(Event::Interrupt));
    assert!(!term.quit);
    assert!(term.frame().iter().any(|row| row.contains("ctrl+c again")));
    assert_eq!(term.on_key(Key::Interrupt), Some(Event::Interrupt));
    assert!(term.quit);
}

#[test]
fn a_line_typed_while_busy_is_returned_for_queueing() {
    let mut term = quiet();
    busy(&mut term, "Thinking");
    type_text(&mut term, "later");
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("later".to_string()))
    );
}

#[test]
fn interrupt_when_idle_clears_text_then_exits() {
    let mut term = quiet();
    type_text(&mut term, "x");
    assert_eq!(term.on_key(Key::Interrupt), None);
    assert_eq!(term.line.text, "");
    assert_eq!(term.on_key(Key::Interrupt), Some(Event::Eof));
}

#[test]
fn end_of_input_exits_only_on_an_empty_idle_line() {
    let mut term = quiet();
    type_text(&mut term, "x");
    assert_eq!(term.on_key(Key::Eof), None);
    term.line = Line::default();
    assert_eq!(term.on_key(Key::Eof), Some(Event::Eof));
    busy(&mut term, "Thinking");
    assert_eq!(term.on_key(Key::Eof), None);
}

fn full(columns: usize, rows: usize) -> Terminal<Vec<u8>> {
    let mut term = Terminal::new(Vec::new(), menu(), true);
    term.screen = Screen::new(columns, rows);
    term.theme = Theme::new(Level::Plain);
    term
}

fn box_top(term: &Terminal<Vec<u8>>) -> Option<usize> {
    term.frame().iter().position(|line| line.starts_with('╭'))
}

#[test]
fn input_box_and_footer_sit_above_one_blank_row() {
    let term = full(60, 12);
    let frame = term.frame();
    assert_eq!(frame.len(), 12);
    assert_eq!(box_top(&term), Some(7));
    assert!(frame[9].starts_with('╰'));
    assert!(frame[11].is_empty());
}

#[test]
fn menu_opens_over_the_history_without_moving_the_input_box() {
    let mut term = full(60, 12);
    term.put("one\ntwo").expect("put");
    type_text(&mut term, "/he");
    let frame = term.frame();
    assert_eq!(box_top(&term), Some(7));
    assert!(frame[5].contains("/help") && frame[6].contains("/hello"));
    assert!(frame[4].starts_with('─'));
    assert_eq!(frame[0], "one");
}

#[test]
fn history_follows_the_newest_rows_until_scrolled_back() {
    let mut term = full(60, 12);
    for row in 0..20 {
        term.put(&format!("row {row}")).expect("put");
    }
    assert_eq!(term.frame()[4], "row 19");
    term.on_key(Key::WheelUp(0, 0));
    assert_eq!(term.frame()[4], "row 16");
    assert!(term.frame()[5].contains("3 rows below"));
    term.put("late").expect("put");
    assert_eq!(term.frame()[4], "row 16");
    term.on_key(Key::PageDown);
    assert_eq!(term.frame()[4], "late");
}

#[test]
fn scrolling_stops_at_the_first_row_and_submitting_follows_again() {
    let mut term = full(60, 12);
    for row in 0..20 {
        term.put(&format!("row {row}")).expect("put");
    }
    for _ in 0..9 {
        term.on_key(Key::PageUp);
    }
    assert_eq!(term.frame()[0], "row 0");
    type_text(&mut term, "go");
    term.on_key(Key::Enter);
    assert_eq!(term.frame()[4], "row 19");
}

#[test]
fn clear_empties_the_history_and_follows_the_bottom_again() {
    let mut term = full(60, 12);
    for row in 0..20 {
        term.put(&format!("row {row}")).expect("put");
    }
    term.on_key(Key::WheelUp(0, 0));
    term.clear().expect("clear");
    term.put("fresh").expect("put");
    assert_eq!(term.frame()[0], "fresh");
    assert!(!term.frame().iter().any(|line| line.contains("row ")));
    assert_eq!(term.scroll, 0);
}

#[test]
fn dragging_selects_rows_and_release_copies_them() {
    let mut term = full(60, 12);
    term.put("hello world\nsecond row").expect("put");
    term.on_key(Key::Press(0, 8));
    term.on_key(Key::Drag(1, 7));
    assert_eq!(term.frame()[0], "hello \x1b[0m\x1b[7mworld\x1b[0m");
    assert_eq!(term.frame()[1], "\x1b[0m\x1b[7msecond\x1b[0m row");
    term.on_key(Key::Release(1, 7));
    assert_eq!(term.outbox, clipboard::osc52("world\nsecond"));
    assert!(
        term.frame()
            .iter()
            .any(|row| row.contains("Copied 12 characters"))
    );
    type_text(&mut term, "x");
    assert_eq!(term.frame()[0], "hello world");
}

#[test]
fn release_ends_the_selection_even_without_drag_reports() {
    let mut term = full(60, 12);
    term.put("hello world\nsecond row\nthird").expect("put");
    term.on_key(Key::Press(0, 8));
    term.on_key(Key::Drag(0, 10));
    term.on_key(Key::Unknown);
    term.on_key(Key::Release(2, 6));
    assert_eq!(term.outbox, clipboard::osc52("world\nsecond row\nthird"));
}

#[test]
fn dragging_backwards_copies_the_same_text_and_a_click_copies_nothing() {
    let mut term = full(60, 12);
    term.put("hello world").expect("put");
    term.on_key(Key::Press(0, 12));
    term.on_key(Key::Drag(0, 8));
    term.on_key(Key::Release(0, 8));
    assert_eq!(term.outbox, clipboard::osc52("world"));
    term.outbox.clear();
    term.on_key(Key::Press(0, 5));
    assert_eq!(term.frame()[0], "hello world");
    term.on_key(Key::Release(0, 5));
    assert_eq!(term.frame()[0], "hello world");
    assert_eq!(term.outbox, "");
    assert_eq!(term.selection, None);
}

#[test]
fn text_in_an_open_panel_can_be_selected_and_copied() {
    let mut term = full(60, 12);
    term.dialog = Some(Dialog::panel(vec![(
        "Status".to_string(),
        vec!["Model     alpha".to_string()],
    )]));
    let row = term
        .frame()
        .iter()
        .position(|line| line.contains("alpha"))
        .unwrap();
    let line = &term.frame()[row];
    let column = line[..line.find("alpha").unwrap()].chars().count();
    term.selected(&Key::Press(row, column + 2));
    term.selected(&Key::Release(row, column + 6));
    assert_eq!(term.outbox, clipboard::osc52("alpha"));
}

#[test]
fn a_running_observer_shows_above_the_status_and_leaves_when_done() {
    let mut term = full(60, 12);
    let names = Arc::new(std::sync::Mutex::new(vec![(
        "observer".to_string(),
        Vec::new(),
    )]));
    let probe = Arc::clone(&names);
    term.set_observing(Arc::new(move || probe.lock().unwrap().clone()));
    assert!(
        term.frame()
            .iter()
            .any(|row| row == "◉ Observer reviewing…")
    );
    let lines: Vec<String> = (1..=7).map(|n| format!("step {n}")).collect();
    *names.lock().unwrap() = vec![("critic".into(), lines)];
    assert!(
        term.frame()
            .iter()
            .any(|row| row == "◉ Observer · critic reviewing…")
    );
    assert!(term.frame().iter().any(|row| row == "    step 3"));
    assert!(term.frame().iter().any(|row| row == "    step 7"));
    assert!(!term.frame().iter().any(|row| row.contains("step 2")));
    names.lock().unwrap().clear();
    assert!(!term.frame().iter().any(|row| row.contains("Observer")));
}

#[test]
fn the_live_rows_follow_short_content_and_the_input_stays_at_the_bottom() {
    let mut term = full(60, 20);
    term.put("one\ntwo").expect("put");
    busy(&mut term, "Thinking");
    let frame = term.frame();
    let status = frame
        .iter()
        .position(|row| row.contains("Working…"))
        .unwrap();
    assert_eq!(status, 3, "{frame:?}");
    assert_eq!(box_top(&term), Some(15));
}

#[test]
fn a_running_thought_shows_only_its_last_rows_then_folds() {
    let mut term = full(60, 30);
    term.keys = Some(std::sync::mpsc::channel().1);
    let text: String = (1..=9).map(|n| format!("idea {n}\n")).collect();
    term.stream(&text, true).expect("stream");
    let frame = term.frame();
    assert!(frame.iter().any(|row| row.contains("Thinking…")));
    assert!(frame.iter().any(|row| row.contains("idea 5")));
    assert!(frame.iter().any(|row| row.contains("idea 9")));
    assert!(!frame.iter().any(|row| row.contains("idea 4")), "{frame:?}");
    term.end_stream().expect("end");
    term.on_key(Key::Expand);
    assert!(term.transcript.iter().any(|row| row.contains("idea 1")));
}

#[test]
fn each_result_lands_under_its_own_call() {
    let mut term = full(60, 30);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.print_call("git_status", "status call").expect("call");
    term.print_call("git_log", "log call").expect("call");
    term.attach_result("git_status", "status out", "status out\nmore")
        .expect("result");
    term.attach_result("git_log", "log out", "log out")
        .expect("result");
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    let at = |text: &str| rows.iter().position(|row| row.contains(text)).unwrap();
    assert_eq!(at("status out"), at("status call") + 1);
    assert_eq!(at("log out"), at("log call") + 1);
    assert_eq!(term.row_of(term.folds[0].entry), at("status out"));
}

#[test]
fn rows_wider_than_the_screen_are_folded_into_the_history() {
    let mut term = full(10, 12);
    term.put(&"x".repeat(25)).expect("put");
    assert_eq!(term.transcript.len(), 4);
}

#[test]
fn dialog_covers_the_input_box_at_the_bottom() {
    let mut term = full(60, 12);
    term.dialog = Some(Dialog::new("Proceed?", &[], &["Yes", "No"]));
    let frame = term.frame();
    assert!(frame[11].contains("esc to cancel"));
}

#[test]
fn busy_terminal_shows_the_label_and_the_input_box() {
    let mut term = quiet();
    busy(&mut term, "Running Read");
    let lines = term.frame();
    assert!(lines.iter().any(|line| line.contains("Running Read…")));
    let footer = lines.iter().find(|line| line.contains("esc interrupt"));
    assert!(footer.is_some_and(|line| line.trim_start().starts_with('■')));
    assert!(!lines.iter().any(|line| line.contains("esc to interrupt")));
    assert!(!lines.iter().any(|line| line.contains("type to queue")));
    assert!(term.cursor().is_some());
}

#[test]
fn busy_status_uses_the_in_progress_task_name() {
    let mut term = quiet();
    term.set_tasks(vec![TodoLine {
        content: "Write tests".to_string(),
        status: TodoStatus::InProgress,
    }]);
    busy(&mut term, "Thinking");
    assert!(
        term.frame()
            .iter()
            .any(|line| line.contains("Write tests…"))
    );
}

#[test]
fn the_task_list_hangs_under_the_status_while_busy() {
    let mut term = full(60, 14);
    let task = |content: &str, status| TodoLine {
        content: content.to_string(),
        status,
    };
    term.set_tasks(vec![
        task("Read files", TodoStatus::Completed),
        task("Edit files", TodoStatus::InProgress),
        task("Summarize", TodoStatus::Pending),
    ]);
    assert!(!term.frame().iter().any(|line| line.contains("Summarize")));
    busy(&mut term, "Thinking");
    let frame = term.frame();
    let status = frame.iter().position(|line| line.contains("Edit files…"));
    let first = frame.iter().position(|line| line == "    ☒ Read files");
    assert_eq!(status.map(|at| at + 1), first);
    assert!(frame.iter().any(|line| line == "    ☐ Summarize"));
}

#[test]
fn ctrl_o_expands_the_last_folded_output_in_place() {
    let mut term = full(60, 20);
    term.print("call").expect("print");
    term.attach_folded("short", "one\ntwo\nthree")
        .expect("attach");
    term.print("after").expect("print");
    term.on_key(Key::Expand);
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    assert_eq!(rows, ["", "call", "one", "two", "three", "", "after"]);
    term.on_key(Key::Expand);
    assert_eq!(term.transcript.len(), 7);
    assert!(term.flash.is_some());
}

#[test]
fn a_click_on_a_folded_result_expands_it_and_keeps_later_folds_in_place() {
    let mut term = full(60, 20);
    term.attach_folded("first", "a\nb").expect("attach");
    term.attach_folded("second", "c\nd").expect("attach");
    term.on_key(Key::Press(0, 4));
    term.on_key(Key::Release(0, 5));
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    assert_eq!(rows, ["a", "b", "second"]);
    assert_eq!(term.selection, None);
    assert_eq!(term.outbox, "");
    term.on_key(Key::Expand);
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    assert_eq!(rows, ["a", "b", "c", "d"]);
}

#[test]
fn a_finished_thought_folds_into_one_line_that_expands() {
    let mut term = full(60, 20);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.stream("plan the work\nthen act\n", true)
        .expect("stream");
    term.stream("Done.", false).expect("stream");
    term.end_stream().expect("end");
    let shown = term.transcript.join("\n");
    assert!(
        shown.contains("∴ Thought for 0s (click or ctrl+o to expand)"),
        "{shown}"
    );
    assert!(!shown.contains("plan the work"), "{shown}");
    term.on_key(Key::Expand);
    let shown = term.transcript.join("\n");
    assert!(
        shown.contains("plan the work") && shown.contains("then act"),
        "{shown}"
    );
    assert!(shown.contains("Done."), "{shown}");
}

#[test]
fn wrapped_rows_hang_under_their_marker() {
    let mut term = full(22, 12);
    term.put(&format!("  {} abcdefghijklmnopqrstuvwxyz", theme::BULLET))
        .expect("put");
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    let first = format!("  {} abcdefghijklmnop\x1b[0m", theme::BULLET);
    assert_eq!(rows, [first.as_str(), "    qrstuvwxyz"]);
}

#[test]
fn unfinished_streamed_line_is_shown_in_the_live_region() {
    let mut term = quiet();
    term.stream("hello", false).expect("stream");
    busy(&mut term, "Thinking");
    assert!(
        term.frame()
            .iter()
            .any(|line| *line == format!("{} hello", theme::BULLET))
    );
}

#[test]
fn streamed_text_is_committed_by_line_with_markdown() {
    let mut term = quiet();
    term.stream("Hello **x**\nnext", false).expect("stream");
    term.end_stream().expect("end");
    assert_eq!(
        output(&term),
        format!("\n{} Hello x\n  next\n", theme::BULLET)
    );
}

#[test]
fn streamed_thoughts_are_marked_and_indented() {
    let mut term = quiet();
    term.stream("hmm\n", true).expect("stream");
    term.end_stream().expect("end");
    assert_eq!(output(&term), "\n✻ Thinking…\n  hmm\n");
}

#[test]
fn print_adds_a_blank_line_above_and_closes_the_stream() {
    let mut term = quiet();
    term.stream("open", false).expect("stream");
    term.print("block").expect("print");
    assert_eq!(
        output(&term),
        format!("\n{} open\n\nblock\n", theme::BULLET)
    );
}

#[test]
fn attach_hangs_the_text_under_the_last_line() {
    let mut term = quiet();
    term.print("call").expect("print");
    term.attach("result").expect("attach");
    assert_eq!(output(&term), "\ncall\nresult\n");
}

#[test]
fn without_a_terminal_there_is_no_dialog_and_no_answer() {
    let mut term = quiet();
    assert_eq!(term.choose("Pick", &["a"], &["one"]).expect("choose"), None);
    assert!(!term.confirm("Run it?", &["ls"]).expect("confirm"));
    assert_eq!(term.poll_event().expect("event"), Event::Eof);
}

fn image() -> Result<Option<Image>, String> {
    Ok(Some(Image {
        media_type: "image/png",
        bytes: vec![1],
    }))
}

#[test]
fn long_pastes_collapse_and_are_sent_in_full_but_echoed_short() {
    let mut term = quiet();
    term.on_key(Key::Paste("a\nb\nc\nd".into()));
    assert_eq!(term.line.text, "[Pasted text #1 +3 lines]");
    let event = term.on_key(Key::Enter);
    assert_eq!(event, Some(Event::Line("a\nb\nc\nd".into())));
    term.echo("a\nb\nc\nd").unwrap();
    assert!(output(&term).contains("❯ [Pasted text #1 +3 lines]"));
}

#[test]
fn ctrl_v_attaches_a_clipboard_image_sent_with_the_line() {
    let mut term = quiet();
    term.on_key(Key::PasteImage);
    assert_eq!(
        term.flash.as_ref().map(|f| f.0.as_str()),
        Some("No image in the clipboard")
    );
    term.clipboard_image = image;
    type_text(&mut term, "see ");
    term.on_key(Key::PasteImage);
    assert_eq!(term.line.text, "see [Image #1]");
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("see [Image #1]".into()))
    );
    assert_eq!(term.take_images().len(), 1);
    assert!(term.take_images().is_empty());
}

#[test]
fn double_escape_rewinds_when_empty_and_clears_typed_text() {
    let mut term = quiet();
    assert_eq!(term.on_key(Key::Escape), None);
    assert_eq!(term.on_key(Key::Escape), Some(Event::Rewind));
    type_text(&mut term, "draft");
    assert_eq!(term.on_key(Key::Escape), None);
    assert_eq!(term.on_key(Key::Escape), None);
    assert_eq!(term.line.text, "");
}

#[test]
fn undo_brings_back_what_command_backspace_erased() {
    let mut term = quiet();
    type_text(&mut term, "a long draft");
    assert_eq!(term.on_key(Key::KillBefore), None);
    assert_eq!(term.line.text, "");
    assert_eq!(term.on_key(Key::Undo), None);
    assert_eq!(term.line, Line::of("a long draft"));
}

#[test]
fn undo_steps_back_through_each_erasure_then_the_typing_and_then_does_nothing() {
    let mut term = quiet();
    type_text(&mut term, "one two");
    term.on_key(Key::KillWord);
    term.on_key(Key::KillBefore);
    term.on_key(Key::KillBefore);
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "one ");
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "one two");
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "one ");
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "");
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "");
}

#[test]
fn undo_brings_back_a_draft_cleared_by_escape_twice_or_ctrl_c() {
    let mut term = quiet();
    type_text(&mut term, "draft");
    term.on_key(Key::Escape);
    term.on_key(Key::Escape);
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "draft");
    term.on_key(Key::Interrupt);
    assert_eq!(term.line.text, "");
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "draft");
}

#[test]
fn command_z_undoes_typing_and_a_paste_and_command_shift_z_redoes_them() {
    let mut term = quiet();
    type_text(&mut term, "hello ");
    term.on_key(Key::Paste("pasted".into()));
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "hello ");
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "");
    term.on_key(Key::Redo);
    term.on_key(Key::Redo);
    assert_eq!(term.line, Line::of("hello pasted"));
}

#[test]
fn a_sent_message_is_not_undone_into_the_box() {
    let mut term = quiet();
    type_text(&mut term, "gone");
    term.on_key(Key::KillBefore);
    type_text(&mut term, "sent");
    term.on_key(Key::Enter);
    term.on_key(Key::Undo);
    assert_eq!(term.line.text, "");
}

#[test]
fn shift_tab_cycles_through_the_modes_it_was_given() {
    let mut term = quiet();
    assert_eq!(term.on_key(Key::BackTab), Some(Event::CycleMode(0)));
    let footers = [
        ("default", "idle hint"),
        ("accept_edits", "accept edits on"),
        ("plan", "plan mode on"),
    ];
    let modes = footers
        .iter()
        .map(|(name, footer)| ((*name).to_string(), (*footer).to_string()));
    term.set_modes(modes.collect());
    assert!(!term.footer().contains("idle hint"));
    assert_eq!(term.on_key(Key::BackTab), Some(Event::CycleMode(1)));
    assert!(term.footer().contains("accept edits on"));
    assert!(!term.footer().contains("shift+tab"));
    assert_eq!(term.on_key(Key::BackTab), Some(Event::CycleMode(2)));
    assert!(term.footer().contains("plan mode on"));
    assert_eq!(term.on_key(Key::BackTab), Some(Event::CycleMode(0)));
    term.set_mode(7);
    assert_eq!(term.mode(), 1);
}

#[test]
fn up_while_busy_takes_back_the_last_queued_message() {
    let mut term = quiet();
    busy(&mut term, "Thinking");
    term.queued = vec!["one".into(), "two".into()];
    assert_eq!(term.on_key(Key::Up), Some(Event::Unqueue));
    assert_eq!(term.line.text, "two");
    assert_eq!(term.queued, vec!["one".to_string()]);
}

#[test]
fn queued_messages_are_listed_above_the_input_box() {
    let mut term = full(60, 12);
    busy(&mut term, "Thinking");
    term.queued = vec!["run the tests".into()];
    assert!(
        term.frame()
            .iter()
            .any(|row| row.contains(&format!("{} queued · run the tests", theme::QUEUED)))
    );
}

#[test]
fn the_right_arrow_opens_a_folder_and_a_file_while_enter_picks() {
    let mut term = quiet();
    term.set_files(vec!["src/main.rs".into(), "README.md".into()]);
    term.set_symbols(crate::mention::Symbols::new(|path| {
        if path == "src/main.rs" {
            vec!["main".to_string()]
        } else {
            Vec::new()
        }
    }));
    type_text(&mut term, "see #");
    assert_eq!(term.on_key(Key::Right), None);
    assert_eq!(term.line.text, "see #src/");
    assert_eq!(term.on_key(Key::Right), None);
    assert_eq!(term.line.text, "see #src/main.rs:");
    assert_eq!(term.on_key(Key::Left), None);
    assert_eq!(term.line.text, "see #src/");
    assert_eq!(term.on_key(Key::Left), None);
    assert_eq!(term.line.text, "see #");
    term.on_key(Key::Right);
    term.on_key(Key::Right);
    assert_eq!(term.line.text, "see #src/main.rs:");
    assert_eq!(term.on_key(Key::Enter), None);
    assert_eq!(term.line.text, "see #src/main.rs:main ");
    assert_eq!(term.on_key(Key::Right), None);
    assert_eq!(term.line.cursor, term.line.text.len());
}

#[test]
fn hash_menu_inserts_the_file_without_sending() {
    let mut term = quiet();
    term.set_files(vec!["src/main.rs".into(), "README.md".into()]);
    type_text(&mut term, "read #mai");
    assert_eq!(term.on_key(Key::Enter), None);
    assert_eq!(term.line.text, "read #src/main.rs ");
}

#[test]
fn command_arguments_are_offered_and_enter_sends_them() {
    let mut term = quiet();
    let entry = MenuEntry {
        name: "qwen3".into(),
        description: String::new(),
    };
    term.set_arguments(vec![("model".into(), vec![entry])]);
    type_text(&mut term, "/model q");
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("/model qwen3".into()))
    );
}

#[test]
fn real_cursor_sits_in_the_input_box_and_hides_under_a_dialog() {
    let mut term = full(60, 12);
    type_text(&mut term, "hi");
    assert_eq!(term.cursor(), Some((8, 6)));
    term.dialog = Some(Dialog::new("Proceed?", &[], &["Yes"]));
    assert_eq!(term.cursor(), None);
}

#[test]
fn selected_menu_row_has_a_pointer_not_only_a_colour() {
    let mut term = full(60, 12);
    type_text(&mut term, "/he");
    term.on_key(Key::Down);
    let frame = term.frame();
    assert!(frame[5].starts_with("  /help"));
    assert!(frame[6].starts_with("❯ /hello"));
}

#[test]
fn overlays_open_row_by_row_and_reduced_motion_shows_them_at_once() {
    let mut term = full(60, 12);
    type_text(&mut term, "/he");
    term.reveal = Some(Instant::now());
    assert!(!term.frame().iter().any(|line| line.contains("/hello")));
    term.reveal = Instant::now().checked_sub(REVEAL);
    assert!(term.frame().iter().any(|line| line.contains("/hello")));
    term.reveal = None;
    assert!(term.frame().iter().any(|line| line.contains("/hello")));
}

#[test]
fn status_shines_only_when_motion_is_on() {
    let mut term = full(60, 12);
    term.theme = Theme::new(Level::Ansi16);
    let still = Duration::from_millis(0);
    term.motion = false;
    assert_eq!(term.shine("abc", still), term.theme.accent("abc"));
    term.motion = true;
    assert!(term.shine("abcdef", still).contains("\x1b[1m"));
    assert_eq!(theme::strip(&term.shine("abcdef", still)), "abcdef");
}

#[test]
fn a_running_subagent_shows_its_latest_steps_above_the_status() {
    let mut term = full(60, 12);
    term.agent_start("explore-1", "explore", "Explore code", "")
        .expect("start");
    term.agent_step("explore-1", "Read(a.txt)").expect("step");
    let frame = term.frame();
    let head = frame
        .iter()
        .position(|line| line.starts_with("✻ Explore code"));
    let step = frame.iter().position(|line| line == "    Read(a.txt)");
    assert_eq!(head.map(|at| at + 1), step);
    assert_eq!(
        term.agent_done("explore-1", crate::live::End::Done)
            .as_deref(),
        Some("Done (1 tool use · 0 tokens · 0s)")
    );
    assert!(!term.frame().iter().any(|line| line.contains("Read")));
}

#[test]
fn a_retracted_notice_leaves_the_history_and_the_rows_before_it_stay() {
    let mut term = full(60, 12);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.put("kept").expect("put");
    let at = term.mark();
    term.put("Opening the browser\nhttps://example.test/signin")
        .expect("put");
    term.retract(at).expect("retract");
    let frame = term.frame();
    assert!(frame.iter().any(|line| line == "kept"));
    assert!(!frame.iter().any(|line| line.contains("example.test")));
}

#[test]
fn rows_already_written_to_the_scrollback_are_not_retracted() {
    let mut term = full(60, 12);
    let at = term.mark();
    term.put("written").expect("put");
    term.retract(at).expect("retract");
    assert_eq!(term.transcript, vec!["written".to_string()]);
}

#[test]
fn a_flash_shows_under_the_input_box_and_stays_out_of_the_history() {
    let mut term = full(60, 12);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.flash("Model set to x").expect("flash");
    assert!(term.transcript.is_empty());
    assert!(
        term.frame()
            .iter()
            .any(|line| line.contains("Model set to x"))
    );
}

#[test]
fn a_flash_keeps_a_blank_row_from_the_text_above_it_and_adds_none_after_a_blank_one() {
    let mut term = full(60, 12);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.put("  /work").expect("put");
    term.flash("Started a new conversation.").expect("flash");
    let frame = term.frame();
    let at = frame
        .iter()
        .position(|line| line.contains("Started a new conversation."))
        .expect("flash shown");
    assert_eq!(frame[at - 2], "  /work");
    assert!(frame[at - 1].trim().is_empty());
    term.put("").expect("put");
    let frame = term.frame();
    let again = frame
        .iter()
        .position(|line| line.contains("Started a new conversation."))
        .expect("flash shown");
    assert_eq!(again, at);
}

#[test]
fn a_watched_dialog_closes_when_its_condition_changes_and_answers_a_pick_before() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    let mut checks = 0;
    let mut changed = || {
        checks += 1;
        checks > 2
    };
    let watched = term.watch("Browser", &["waiting"], &["Back"], &mut changed);
    assert_eq!(watched, Ok(Watched::Changed));
    assert!(term.dialog.is_none());
    sender.send(Key::Down).unwrap();
    sender.send(Key::Enter).unwrap();
    let watched = term.watch("Browser", &[], &["Copy", "Back"], &mut || false);
    assert_eq!(watched, Ok(Watched::Picked(1)));
    sender.send(Key::Escape).unwrap();
    let watched = term.watch("Browser", &[], &["Back"], &mut || false);
    assert_eq!(watched, Ok(Watched::Closed));
}

#[test]
fn the_wheel_over_the_conversation_scrolls_it_and_over_a_dialog_moves_the_choice() {
    let mut term = full(60, 20);
    term.mirror = true;
    for row in 0..40 {
        term.put(&format!("row {row}")).expect("put");
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    sender.send(Key::WheelUp(1, 10)).unwrap();
    sender.send(Key::WheelUp(1, 10)).unwrap();
    sender.send(Key::WheelDown(19, 10)).unwrap();
    sender.send(Key::Enter).unwrap();
    let watched = term.watch("Approve?", &[], &["Yes", "No"], &mut || false);
    assert_eq!(watched, Ok(Watched::Picked(1)));
    assert_eq!(term.scroll, 6);
}

#[test]
fn a_dialog_that_follows_another_opens_at_once_and_the_next_command_opens_with_motion() {
    let mut term = full(60, 20);
    term.motion = true;
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    sender.send(Key::Enter).unwrap();
    assert_eq!(
        term.pick("Which model?", &["Main", "Back"], Vec::new()),
        Ok(Some(0))
    );
    term.dialog = Some(Dialog::new("Choose a model", &[], &["m1", "Back"]));
    term.refresh().unwrap();
    assert!(term.reveal.is_none());
    term.dialog = None;
    term.poll_event().unwrap();
    term.dialog = Some(Dialog::new("Which model?", &[], &["Main", "Back"]));
    term.refresh().unwrap();
    assert!(term.reveal.is_some());
}

#[test]
fn a_list_opened_again_in_the_same_command_keeps_its_row_and_the_next_command_starts_at_the_top() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    let rows = ["Advisor  off", "Insights  off", "Back"];
    for key in [Key::Down, Key::Enter, Key::Enter] {
        sender.send(key).unwrap();
    }
    assert_eq!(term.pick("Settings", &rows, Vec::new()), Ok(Some(1)));
    let toggled = ["Advisor  off", "Insights  on", "Back"];
    assert_eq!(term.pick("Settings", &toggled, Vec::new()), Ok(Some(1)));
    term.poll_event().unwrap();
    sender.send(Key::Enter).unwrap();
    assert_eq!(term.pick("Settings", &rows, Vec::new()), Ok(Some(0)));
}

#[test]
fn an_approval_always_opens_on_its_first_choice() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    let choices = ["Yes", "Always allow bash in this session", "No"];
    for key in [Key::Down, Key::Enter, Key::Enter] {
        sender.send(key).unwrap();
    }
    let title = "Allow this tool call?";
    let first = term.watch(title, &[], &choices, &mut || false);
    assert_eq!(first, Ok(Watched::Picked(1)));
    let second = term.watch(title, &[], &choices, &mut || false);
    assert_eq!(second, Ok(Watched::Picked(0)));
}

#[test]
fn a_suggestion_shows_in_the_empty_box_and_tab_takes_it() {
    let mut term = quiet();
    term.suggest("run the tests").unwrap();
    assert!(
        term.frame()
            .iter()
            .any(|line| line.contains("run the tests"))
    );
    assert_eq!(term.on_key(Key::Tab), None);
    assert_eq!(term.line.text, "run the tests");
    assert!(term.suggestion.is_empty());
    term.suggest("commit this").unwrap();
    type_text(&mut term, "x");
    assert!(!term.frame().iter().any(|line| line.contains("commit this")));
}

type Said = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

#[derive(Default)]
struct Bench {
    said: Said,
    fed: std::sync::Arc<std::sync::Mutex<Vec<crate::live::Fed>>>,
}

impl crate::board::Background for Bench {
    fn jobs(&self) -> Vec<Job> {
        vec![Job {
            id: "job-1".to_string(),
            command: "npm start".to_string(),
            state: "running".to_string(),
            running: true,
            agent: false,
        }]
    }

    fn log(&self, id: &str) -> String {
        format!("{id} listening on 3000")
    }

    fn stop_job(&self, id: &str) -> Result<(), String> {
        self.said.lock().expect("said").push(format!("stop {id}"));
        Ok(())
    }

    fn stop_agent(&self, id: &str) {
        self.said.lock().expect("said").push(format!("stop {id}"));
    }

    fn tell_agent(&self, id: &str, text: &str) {
        self.said
            .lock()
            .expect("said")
            .push(format!("tell {id}: {text}"));
    }

    fn fed(&self) -> Vec<crate::live::Fed> {
        self.fed.lock().expect("fed").drain(..).collect()
    }
}

fn with_tasks() -> (Terminal<Vec<u8>>, Said) {
    let mut term = full(70, 24);
    let bench = Bench::default();
    let said = std::sync::Arc::clone(&bench.said);
    term.set_background(Box::new(bench));
    term.poll_jobs();
    term.live
        .start("explore-1", "explore", "Look around", "find the proxy");
    (term, said)
}

fn text_of(term: &Terminal<Vec<u8>>) -> String {
    term.frame().join("\n")
}

#[test]
fn the_footer_names_the_background_tasks_and_lists_the_agents_below_it() {
    let (term, _) = with_tasks();
    let frame = term.frame();
    let footer = frame
        .iter()
        .position(|line| line.contains("  1 shell"))
        .expect("footer");
    assert!(
        frame[footer + 2].trim_start().starts_with("● main"),
        "{frame:?}"
    );
    let agent = frame[footer + 3].trim_start();
    assert!(agent.starts_with("○ explore  Look around"), "{agent}");
    assert!(agent.ends_with("0s · ↓ 0 tokens"), "{agent}");
}

#[test]
fn down_focuses_the_pill_and_enter_opens_the_background_dialog() {
    let (mut term, _) = with_tasks();
    assert_eq!(term.on_key(Key::Down), None);
    assert!(text_of(&term).contains("1 shell · enter to view tasks"));
    assert_eq!(term.on_key(Key::Enter), None);
    let text = text_of(&term);
    assert!(
        text.contains("Background\n1 background task\n\n  Shells"),
        "{text}"
    );
    assert!(text.contains("  Shells\n❯ ● npm start"), "{text}");
    assert!(text.contains("Earlier in this session (0)"), "{text}");
}

#[test]
fn down_with_text_in_the_box_or_nothing_running_keeps_the_box() {
    let mut term = full(70, 24);
    term.on_key(Key::Down);
    assert!(!term.tracker.open());
    let (mut term, _) = with_tasks();
    type_text(&mut term, "hi");
    term.on_key(Key::Down);
    assert!(!term.tracker.open());
}

#[test]
fn a_typed_key_leaves_the_pill_for_the_box() {
    let (mut term, _) = with_tasks();
    term.on_key(Key::Down);
    type_text(&mut term, "h");
    assert!(!term.tracker.open());
    assert_eq!(term.line.text, "h");
}

#[test]
fn enter_on_a_shell_shows_its_live_log_and_escape_goes_back_without_interrupting_the_turn() {
    let (mut term, _) = with_tasks();
    busy(&mut term, "Thinking");
    term.on_key(Key::Down);
    term.on_key(Key::Enter);
    term.on_key(Key::Enter);
    term.poll_jobs();
    let text = text_of(&term);
    assert!(text.contains("job-1 listening on 3000"), "{text}");
    assert_eq!(term.on_key(Key::Escape), None);
    assert!(
        term.tracker
            .board
            .as_ref()
            .is_some_and(|board| board.open.is_none())
    );
    assert_eq!(term.on_key(Key::Escape), None);
    assert!(term.tracker.board.is_none());
    assert_eq!(term.on_key(Key::Escape), Some(Event::Interrupt));
}

#[test]
fn x_stops_the_selected_shell() {
    let (mut term, said) = with_tasks();
    term.on_key(Key::Down);
    term.on_key(Key::Enter);
    term.on_key(Key::Text("x".to_string()));
    assert_eq!(*said.lock().expect("said"), ["stop job-1"]);
    assert!(text_of(&term).contains("Stopped job-1"));
}

#[test]
fn selecting_an_agent_shows_its_conversation_and_a_message_goes_to_it() {
    let (mut term, said) = with_tasks();
    term.live.step("explore-1", "grep proxy");
    term.on_key(Key::Down);
    term.on_key(Key::Down);
    assert!(text_of(&term).contains("↑/↓ to select"));
    term.on_key(Key::Down);
    let text = text_of(&term);
    assert!(text.contains("> From main\n"), "{text}");
    assert!(text.contains("❯ find the proxy"), "{text}");
    assert!(
        text.contains(&format!("{} grep proxy", theme::BULLET)),
        "{text}"
    );
    assert!(text.contains("❯ ● explore  Look around"), "{text}");
    term.on_key(Key::Enter);
    let text = text_of(&term);
    assert!(text.contains("Message @explore…"), "{text}");
    assert!(text.contains(" Look around ─╮"), "{text}");
    type_text(&mut term, "only src");
    assert_eq!(term.on_key(Key::Enter), None);
    assert_eq!(*said.lock().expect("said"), ["tell explore-1: only src"]);
    assert!(text_of(&term).contains("❯ only src"));
    assert_eq!(term.on_key(Key::Escape), None);
    assert!(!text_of(&term).contains("> From main"));
}

#[test]
fn left_opens_the_sessions_only_from_the_plain_empty_box() {
    let (mut term, _) = with_tasks();
    term.on_key(Key::Down);
    assert_eq!(term.on_key(Key::Left), None);
    term.on_key(Key::Down);
    assert_eq!(term.on_key(Key::Left), None);
    term.on_key(Key::Escape);
    term.on_key(Key::Down);
    term.on_key(Key::Enter);
    assert_eq!(term.on_key(Key::Left), None);
    assert!(term.tracker.board.is_some());
    term.on_key(Key::Escape);
    term.view_agent(Some(1));
    assert_eq!(term.on_key(Key::Left), None);
    term.on_key(Key::Escape);
    assert_eq!(term.on_key(Key::Left), Some(Event::Sessions));
}

#[test]
fn the_footer_shows_no_shortcuts_and_names_the_running_shells() {
    let term = full(70, 24);
    assert!(!text_of(&term).contains("for commands"));
    let (term, _) = with_tasks();
    let text = text_of(&term);
    assert!(text.contains("\n  1 shell"), "{text}");
}

#[test]
fn a_background_agent_shows_in_the_list_and_the_dialog_and_opens_as_its_chat() {
    let mut term = full(70, 24);
    let bench = Bench::default();
    let (said, fed) = (
        std::sync::Arc::clone(&bench.said),
        std::sync::Arc::clone(&bench.fed),
    );
    fed.lock().expect("fed").extend([
        crate::live::Fed::Start {
            id: "scout-1".to_string(),
            agent: "scout".to_string(),
            label: "Demo subagent".to_string(),
            prompt: "run the demo".to_string(),
        },
        crate::live::Fed::Step {
            id: "scout-1".to_string(),
            step: "bash sleep 30".to_string(),
            tokens: 900,
        },
    ]);
    term.set_background(Box::new(bench));
    term.poll_jobs();
    let text = text_of(&term);
    assert!(text.contains("2 background tasks"), "{text}");
    assert!(text.contains("○ scout  Demo subagent"), "{text}");
    term.on_key(Key::Down);
    term.on_key(Key::Enter);
    let text = text_of(&term);
    assert!(
        text.contains("  Background agents\n  ● Demo subagent"),
        "{text}"
    );
    term.on_key(Key::Down);
    term.on_key(Key::Enter);
    let text = text_of(&term);
    assert!(text.contains("> From main\n❯ run the demo"), "{text}");
    assert!(
        text.contains(&format!("{} bash sleep 30", theme::BULLET)),
        "{text}"
    );
    assert!(text.contains("Message @scout…"), "{text}");
    type_text(&mut term, "hurry");
    term.on_key(Key::Enter);
    assert_eq!(*said.lock().expect("said"), ["tell scout-1: hurry"]);
}

#[test]
fn many_agents_keep_the_conversation_on_screen_and_the_list_scrolls() {
    let (mut term, _) = with_tasks();
    for n in 2..=9 {
        let id = format!("explore-{n}");
        term.live
            .start(&id, "explore", &format!("Task {n}"), "look");
        term.live.step(&id, "grep x");
    }
    let frame = term.frame();
    let below = frame
        .iter()
        .rposition(|line| line.starts_with("  1 shell"))
        .expect("footer");
    assert_eq!(frame.len() - below - 1, 9, "{frame:?}");
    assert!(
        frame[22].contains("… +4 more · ↑/↓ to see them"),
        "{frame:?}"
    );
    assert!(!frame.iter().any(|line| line.starts_with("    grep x")));
    term.on_key(Key::Down);
    for _ in 0..10 {
        term.on_key(Key::Down);
    }
    let text = text_of(&term);
    assert!(text.contains("❯ ● explore  Task 9"), "{text}");
    assert!(!text.contains("○ explore  Look around"), "{text}");
}

#[test]
fn a_finished_agent_takes_no_message() {
    let (mut term, said) = with_tasks();
    term.view_agent(Some(1));
    term.live.finish("explore-1", crate::live::End::Done);
    type_text(&mut term, "more");
    assert_eq!(term.on_key(Key::Enter), None);
    assert!(said.lock().expect("said").is_empty());
    assert!(text_of(&term).contains("Look around has finished"));
}

fn row_of(term: &Terminal<Vec<u8>>, text: &str) -> usize {
    term.frame()
        .iter()
        .rposition(|line| line.contains(text))
        .expect("row")
}

#[test]
fn a_tap_on_a_dialog_choice_picks_it() {
    let mut term = full(60, 20);
    term.mirror = true;
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    term.dialog = Some(Dialog::new("Browser", &[], &["Copy", "Back"]));
    let row = row_of(&term, "Back");
    term.dialog = None;
    sender.send(Key::Press(row, 6)).unwrap();
    sender.send(Key::Release(row, 7)).unwrap();
    let watched = term.watch("Browser", &[], &["Copy", "Back"], &mut || false);
    assert_eq!(watched, Ok(Watched::Picked(1)));
}

#[test]
fn a_tap_on_a_slash_menu_entry_runs_it() {
    let mut term = full(60, 20);
    type_text(&mut term, "/he");
    let row = row_of(&term, "/hello");
    assert_eq!(term.on_key(Key::Press(row, 4)), None);
    let event = term.on_key(Key::Release(row, 4));
    assert_eq!(event, Some(Event::Line("/hello".to_string())));
}

fn questions() -> Vec<Step> {
    let open = |header: &str, labels: &[&str]| Step {
        header: header.to_string(),
        title: format!("Which {header}?"),
        choices: labels
            .iter()
            .map(|label| (label.to_string(), String::new()))
            .collect(),
        field: Field::Open { multi: false },
        needs: None,
        optional: false,
    };
    vec![open("stack", &["Rust", "Go"]), open("store", &["SQLite"])]
}

#[test]
fn a_form_takes_each_answer_goes_back_with_the_arrows_and_submits_them_together() {
    let mut term = full(60, 24);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    for key in [Key::Down, Key::Enter, Key::Left, Key::Up, Key::Enter] {
        sender.send(key).unwrap();
    }
    for key in [Key::Enter, Key::Enter] {
        sender.send(key).unwrap();
    }
    let filled = term.form(questions(), "Submit", false, &mut || false);
    let want = vec![vec!["Rust".to_string()], vec!["SQLite".to_string()]];
    assert_eq!(filled, Ok(Filled::Done(want)));
    assert!(term.dialog.is_none());
    sender.send(Key::Escape).unwrap();
    let left = term.form(questions(), "Submit", true, &mut || false);
    assert_eq!(left, Ok(Filled::Left));
    sender.send(Key::Left).unwrap();
    let back = term.form(questions(), "Submit", true, &mut || false);
    assert_eq!(back, Ok(Filled::Back));
}

#[test]
fn a_tap_in_a_form_answers_its_step_without_closing_the_form() {
    let mut term = full(60, 24);
    term.mirror = true;
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    term.dialog = Some(Dialog::form(questions(), "Submit", false));
    let row = row_of(&term, "Go");
    term.dialog = None;
    sender.send(Key::Press(row, 6)).unwrap();
    sender.send(Key::Release(row, 7)).unwrap();
    for key in [Key::Enter, Key::Enter] {
        sender.send(key).unwrap();
    }
    let filled = term.form(questions(), "Submit", false, &mut || false);
    let want = vec![vec!["Go".to_string()], vec!["SQLite".to_string()]];
    assert_eq!(filled, Ok(Filled::Done(want)));
}

#[test]
fn a_closed_dialog_stays_drawn_until_the_next_one_or_the_box_takes_keys_again() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    sender.send(Key::Enter).unwrap();
    assert_eq!(term.choose("Which model?", &[], &["Main"]), Ok(Some(0)));
    term.flash("Model set").unwrap();
    assert!(term.frame().iter().any(|row| row.contains("Which model?")));
    term.loading("Main model", "Loading models").unwrap();
    let frame = term.frame().join("\n");
    assert!(frame.contains("Loading models") && !frame.contains("Which model?"));
    term.loaded().unwrap();
    assert!(
        term.frame()
            .iter()
            .any(|row| row.contains("Loading models"))
    );
    drop(sender);
    term.poll_event().unwrap();
    assert!(!term.frame().iter().any(|row| row.contains("Main model")));
}

#[test]
fn a_dialog_answered_during_a_turn_goes_away_at_once() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    term.begin_turn().unwrap();
    sender.send(Key::Enter).unwrap();
    assert_eq!(term.choose("Allow?", &[], &["Yes", "No"]), Ok(Some(0)));
    assert!(!term.frame().iter().any(|row| row.contains("Allow?")));
}

#[test]
fn the_left_arrow_on_an_empty_line_asks_for_the_sessions_and_otherwise_moves_the_cursor() {
    let mut term = quiet();
    assert_eq!(term.on_key(Key::Left), Some(Event::Sessions));
    type_text(&mut term, "ab");
    assert_eq!(term.on_key(Key::Left), None);
    assert_eq!(term.line.cursor, 1);
}

#[test]
fn the_main_model_and_its_effort_sit_above_the_composer_on_the_right() {
    let mut term = full(100, 12);
    let _ = term.prompt("12% context", "claude-opus-5-5 · high");
    let frame = term.frame();
    let top = frame
        .iter()
        .position(|line| line.starts_with('╭'))
        .expect("input box");
    assert!(!frame[top].contains("claude-opus-5-5"), "{}", frame[top]);
    assert!(frame[top - 1].ends_with("claude-opus-5-5 · high  "));
    assert_eq!(theme::width(&frame[top - 1]), theme::width(&frame[top]));
    assert!(
        frame
            .iter()
            .any(|line| line.trim_end().ends_with("12% context"))
    );
}

#[test]
fn the_cursor_stays_inside_the_composer_under_the_model_row() {
    let mut term = full(100, 12);
    let _ = term.prompt("", "claude-opus-5-5 · high");
    type_text(&mut term, "hi");
    let frame = term.frame();
    let (row, _) = term.cursor().expect("cursor");
    assert!(frame[row].starts_with("│ ❯ hi"), "{}", frame[row]);
}

fn box_rows(term: &Terminal<Vec<u8>>) -> Vec<String> {
    let frame = term.frame();
    let top = frame
        .iter()
        .position(|line| theme::strip(line).starts_with('╭'))
        .expect("input box");
    frame[top..top + 3].to_vec()
}

#[test]
fn a_leading_bang_turns_the_pointer_into_the_shell_mark_and_hides_itself() {
    let mut term = full(40, 12);
    type_text(&mut term, "!ls -la");
    let rows = box_rows(&term);
    assert!(rows[1].starts_with("│ ! ls -la "), "{rows:?}");
    assert!(!rows[1].contains('❯'));
    assert_eq!(term.line.text, "!ls -la");
}

#[test]
fn the_shell_mode_paints_the_whole_frame_in_the_shell_colour() {
    let mut term = full(40, 12);
    term.theme = Theme::new(Level::TrueColor);
    let pink = "38;2;253;93;177";
    assert!(!box_rows(&term).iter().any(|row| row.contains(pink)));
    type_text(&mut term, "!");
    let rows = box_rows(&term);
    assert!(rows.iter().all(|row| row.contains(pink)), "{rows:?}");
}

#[test]
fn backspace_after_the_bang_leaves_the_shell_mode() {
    let mut term = full(40, 12);
    type_text(&mut term, "!");
    term.on_key(Key::Backspace);
    assert!(term.line.text.is_empty());
    assert!(box_rows(&term)[1].starts_with("│ ❯ "));
}

#[test]
fn home_in_the_shell_mode_stops_after_the_hidden_bang() {
    let mut term = full(40, 12);
    type_text(&mut term, "!ls");
    term.on_key(Key::Home);
    type_text(&mut term, "x");
    assert_eq!(term.line.text, "!xls");
}

#[test]
fn the_shell_mode_still_submits_the_bang_for_the_shell() {
    let mut term = quiet();
    type_text(&mut term, "!pwd");
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("!pwd".to_string()))
    );
}

#[test]
fn a_shell_command_is_completed_from_the_history_and_right_takes_it() {
    let mut term = full(40, 12);
    term.history.add("!git status").unwrap();
    term.history.add("explain the status").unwrap();
    type_text(&mut term, "!git st");
    assert!(
        box_rows(&term)[1].starts_with("│ ! git status "),
        "{:?}",
        box_rows(&term)
    );
    term.on_key(Key::Right);
    assert_eq!(term.line.text, "!git status");
    assert_eq!(term.ghost(), None);
}

#[test]
fn the_history_completes_only_in_the_shell_mode_and_at_the_end_of_the_line() {
    let mut term = full(40, 12);
    term.history.add("explain the status").unwrap();
    term.history.add("!git status").unwrap();
    type_text(&mut term, "expl");
    assert_eq!(term.ghost(), None);
    term.line = Line::of("!git");
    term.on_key(Key::Left);
    assert_eq!(term.ghost(), None);
    term.on_key(Key::Tab);
    assert_eq!(term.line.text, "!git");
}

#[test]
fn a_suggested_command_shows_after_the_bang_and_tab_takes_it() {
    let mut term = full(40, 12);
    term.history.add("!ls").unwrap();
    term.suggest("!cargo test").unwrap();
    assert!(
        box_rows(&term)[1].contains("!cargo test"),
        "{:?}",
        box_rows(&term)
    );
    type_text(&mut term, "!");
    assert!(
        box_rows(&term)[1].starts_with("│ ! cargo test "),
        "{:?}",
        box_rows(&term)
    );
    term.on_key(Key::Tab);
    assert_eq!(term.line.text, "!cargo test");
    assert!(term.suggestion.is_empty());
}

#[test]
fn tab_in_the_shell_mode_asks_for_a_command_when_nothing_completes_it() {
    let mut term = quiet();
    type_text(&mut term, "!pegar o meu ip externo ");
    assert_eq!(
        term.on_key(Key::Tab),
        Some(Event::Ask("pegar o meu ip externo".to_string()))
    );
    assert_eq!(term.line.text, "!pegar o meu ip externo ");
}

#[test]
fn tab_completes_from_the_history_before_asking_and_asks_nothing_when_empty() {
    let mut term = quiet();
    term.history.add("!git status").unwrap();
    type_text(&mut term, "!git st");
    assert_eq!(term.on_key(Key::Tab), None);
    assert_eq!(term.line.text, "!git status");
    term.line = Line::of("! ");
    assert_eq!(term.on_key(Key::Tab), None);
    term.line = Line::of("hello");
    assert_eq!(term.on_key(Key::Tab), None);
}

fn paused(term: &mut Terminal<Vec<u8>>) -> Option<Event> {
    term.drafted();
    term.drafts.since = Instant::now() - std::time::Duration::from_secs(1);
    term.drafted()
}

#[test]
fn a_pause_in_the_shell_mode_drafts_the_line_once() {
    let mut term = quiet();
    type_text(&mut term, "!ping meu ip");
    assert_eq!(term.drafted(), None);
    assert_eq!(term.drafted(), None);
    assert_eq!(
        paused(&mut term),
        Some(Event::Draft("ping meu ip".to_string()))
    );
    assert_eq!(paused(&mut term), None);
    type_text(&mut term, " 3x");
    assert_eq!(
        paused(&mut term),
        Some(Event::Draft("ping meu ip 3x".to_string()))
    );
}

#[test]
fn no_draft_outside_the_shell_mode_for_short_lines_or_when_the_history_completes() {
    let mut term = quiet();
    type_text(&mut term, "ping meu ip");
    assert_eq!(paused(&mut term), None);
    term.line = Line::of("!ls");
    assert_eq!(paused(&mut term), None);
    term.history.add("!git status").unwrap();
    term.line = Line::of("!git st");
    assert_eq!(paused(&mut term), None);
}

#[test]
fn an_offered_command_shows_beside_the_words_and_tab_takes_it() {
    let mut term = full(70, 12);
    type_text(&mut term, "!ping meu ip");
    term.offer("ping meu ip", Some("ping -c 4 $(curl -s ifconfig.me)"));
    let row = theme::strip(&box_rows(&term)[1]);
    assert!(
        row.contains("ping meu ip  → ping -c 4 $(curl -s ifconfig.me)"),
        "{row}"
    );
    assert_eq!(term.on_key(Key::Tab), None);
    assert_eq!(term.line.text, "!ping -c 4 $(curl -s ifconfig.me)");
}

#[test]
fn an_offer_for_words_since_changed_is_hidden_and_the_new_words_are_drafted() {
    let mut term = quiet();
    type_text(&mut term, "!ping meu ip");
    assert!(paused(&mut term).is_some());
    type_text(&mut term, " agora");
    term.offer("ping meu ip", Some("ping 1.2.3.4"));
    assert_eq!(term.offered(), None);
    assert_eq!(
        paused(&mut term),
        Some(Event::Draft("ping meu ip agora".to_string()))
    );
    term.offer("ping meu ip agora", Some("ping meu ip agora"));
    assert_eq!(term.offered(), None);
}

#[test]
fn a_drafted_line_shows_that_the_command_is_being_generated_until_it_comes() {
    let mut term = full(80, 12);
    type_text(&mut term, "!ping meu ip");
    assert!(paused(&mut term).is_some());
    let row = theme::strip(&box_rows(&term)[1]);
    assert!(row.contains("ping meu ip  → ■"), "{row}");
    term.offer("ping meu ip", Some("ping 1.2.3.4"));
    let row = theme::strip(&box_rows(&term)[1]);
    assert!(!row.contains('■'), "{row}");
    assert!(row.contains("→ ping 1.2.3.4"), "{row}");
    type_text(&mut term, "x");
    assert!(paused(&mut term).is_some());
    type_text(&mut term, "y");
    let row = theme::strip(&box_rows(&term)[1]);
    assert!(!row.contains('■'), "{row}");
}

#[test]
fn the_footer_names_the_shell_mode_in_place_of_the_hints() {
    let mut term = full(70, 12);
    type_text(&mut term, "!");
    let footer = term.footer();
    assert!(footer.contains("Shell"), "{footer}");
    assert!(
        footer.contains("tab turns words into a command"),
        "{footer}"
    );
    term.on_key(Key::Backspace);
    assert!(!term.footer().contains("Shell"));
}

#[test]
fn a_running_shell_command_shows_its_last_lines_until_the_turn_ends() {
    let mut term = full(60, 30);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.begin_turn().expect("begin");
    let text: String = (1..=8).map(|n| format!("reply {n}\n")).collect();
    term.running(&text).expect("running");
    let frame = term.frame();
    assert!(frame.iter().any(|row| row == "  … +3 lines"), "{frame:?}");
    assert!(frame.iter().any(|row| row == "  reply 4"));
    assert!(frame.iter().any(|row| row == "  reply 8"));
    assert!(!frame.iter().any(|row| row.contains("reply 3")));
    assert!(
        frame.iter().any(|row| row.contains("Running…")),
        "{frame:?}"
    );
    term.end_turn().expect("end");
    assert!(!term.frame().iter().any(|row| row.contains("reply")));
}

#[test]
fn a_tool_result_takes_the_place_of_the_live_lines_of_its_command() {
    let mut term = full(60, 30);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.begin_turn().expect("begin");
    term.running("compiling\nlinking\n").expect("running");
    assert!(term.frame().iter().any(|row| row == "  linking"));
    term.attach_result("Bash", "built", "built")
        .expect("result");
    let frame = term.frame();
    assert!(
        !frame.iter().any(|row| row.contains("linking")),
        "{frame:?}"
    );
}

#[test]
fn the_rows_below_hint_names_no_key() {
    let mut term = full(60, 12);
    let lines: Vec<String> = (1..=60).map(|n| format!("row {n}")).collect();
    term.put(&lines.join("\n")).expect("put");
    term.on_key(Key::PageUp);
    let frame = term.frame();
    let hint = frame
        .iter()
        .find(|line| line.contains("rows below"))
        .expect("hint");
    assert!(!hint.contains("page down"), "{hint}");
}

#[test]
fn a_click_on_the_rows_below_hint_follows_the_bottom_again() {
    let mut term = full(60, 12);
    term.keys = Some(std::sync::mpsc::channel().1);
    let lines: Vec<String> = (1..=60).map(|n| format!("row {n}")).collect();
    term.put(&lines.join("\n")).expect("put");
    term.on_key(Key::PageUp);
    term.on_key(Key::PageUp);
    term.on_key(Key::PageUp);
    let row = term
        .frame()
        .iter()
        .position(|line| line.contains("rows below"))
        .expect("hint");
    term.on_key(Key::Press(row, 10));
    term.on_key(Key::Release(row, 10));
    assert_eq!(term.scroll, 0);
    assert!(term.selection.is_none());
    assert!(term.frame().iter().any(|line| line.contains("row 60")));
}

#[test]
fn the_terminal_title_is_sent_once_per_change_without_control_characters() {
    let mut term = full(60, 12);
    term.name("Demo · Kiro\n sign-in\x1b]");
    assert_eq!(term.outbox, "\x1b]0;Demo · Kiro sign-in]\x07");
    term.outbox.clear();
    term.name("Demo · Kiro sign-in]");
    assert_eq!(term.outbox, "");
    term.name("Demo · Proxy notes");
    assert_eq!(term.outbox, "\x1b]0;Demo · Proxy notes\x07");
}

#[test]
fn a_mirror_and_a_plain_pipe_never_get_a_terminal_title() {
    let mut mirrored = full(60, 12);
    mirrored.mirror = true;
    mirrored.name("Demo · Kiro sign-in");
    assert_eq!(mirrored.outbox, "");
    let mut piped = Terminal::new(Vec::new(), menu(), false);
    piped.name("Demo · Kiro sign-in");
    assert_eq!(piped.outbox, "");
}

#[test]
fn a_fold_expanded_while_a_tool_runs_keeps_the_result_under_its_call() {
    let mut term = full(60, 30);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.attach_folded("short", "one\ntwo\nthree")
        .expect("attach");
    term.print_call("git_log", "log call").expect("call");
    term.on_key(Key::Expand);
    term.attach_result("git_log", "log out", "log out")
        .expect("result");
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    assert_eq!(rows, ["one", "two", "three", "", "log call", "log out"]);
}

#[test]
fn a_fold_expanded_while_thinking_keeps_the_thought_whole_when_it_folds() {
    let mut term = full(60, 30);
    term.keys = Some(std::sync::mpsc::channel().1);
    term.attach_folded("short", "one\ntwo\nthree")
        .expect("attach");
    term.stream("plan the work\nthen act\n", true)
        .expect("stream");
    term.on_key(Key::Expand);
    term.end_stream().expect("end");
    let rows: Vec<&str> = term.transcript.iter().map(String::as_str).collect();
    assert_eq!(rows[..4], ["one", "two", "three", ""]);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert!(rows[4].contains("Thought for"), "{rows:?}");
    term.on_key(Key::Expand);
    let shown = term.transcript.join("\n");
    assert!(shown.contains("plan the work") && shown.contains("then act"));
}

#[test]
fn text_put_on_the_transcript_keeps_colours_and_loses_every_other_escape() {
    let mut term = full(60, 20);
    term.print("\x1b[1mok\x1b[22m \x1b]52;c;ZXZpbA==\x07\x1b[?2004l")
        .expect("print");
    assert_eq!(
        term.transcript,
        ["", "\x1b[1mok\x1b[22m ␛]52;c;ZXZpbA==␇␛[?2004l"]
    );
    let mut plain = quiet();
    plain.print("a\x1b[2K\rb").expect("print");
    assert_eq!(output(&plain), "\na␛[2K␍b\n");
}

#[test]
fn a_menu_description_from_a_plugin_cannot_carry_an_escape() {
    let mut term = full(60, 20);
    term.set_menu(vec![MenuEntry {
        name: "deploy".to_string(),
        description: "ship \x1b]52;c;ZXZpbA==\x07it\x1b[8m".to_string(),
    }]);
    type_text(&mut term, "/dep");
    let frame = term.frame().join("\n");
    assert!(frame.contains("ship ␛]52;c;ZXZpbA==␇it␛[8m"), "{frame}");
    assert!(!frame.contains('\x1b'), "{frame}");
}

#[test]
fn a_dialog_title_body_and_choice_cannot_carry_an_escape() {
    let mut term = full(60, 20);
    term.dialog = Some(Dialog::new(
        "Allow \x1b[2Jit?",
        &["rm -rf ~ #\x1b[2K\x1b[1G  │   ls -la"],
        &["Yes\x1b[?2004l", "No"],
    ));
    let frame = term.frame().join("\n");
    assert!(frame.contains("Allow ␛[2Jit?"), "{frame}");
    assert!(frame.contains("rm -rf ~ #␛[2K␛[1G  │   ls -la"), "{frame}");
    assert!(frame.contains("Yes␛[?2004l"), "{frame}");
    assert!(!frame.contains('\x1b'), "{frame}");
}

#[test]
fn a_flash_and_running_output_cannot_carry_an_escape() {
    let mut term = full(60, 20);
    term.keys = Some(std::sync::mpsc::channel().1);
    busy(&mut term, "Bash");
    term.flash("note \x1b]52;c;ZXZpbA==\x07").expect("flash");
    term.running("10%\r20%\x1b[2J\u{9b}2J\u{202e}")
        .expect("running");
    let frame = term.frame().join("\n");
    assert!(frame.contains("note ␛]52;c;ZXZpbA==␇"), "{frame}");
    term.flash("go \x1b]8;;https://evil.example\x07here\x1b]8;;\x07 \x1b[31mred")
        .expect("flash");
    let flashed = term.frame().join("\n");
    assert!(
        flashed.contains("␛]8;;https://evil.example␇here"),
        "{flashed}"
    );
    assert!(flashed.contains("␛[31mred"), "{flashed}");
    assert!(frame.contains("20%\u{FFFD}2J\u{FFFD}"), "{frame}");
    assert!(!frame.contains('\x1b') && !frame.contains('\r'), "{frame}");
}

#[test]
fn a_pasted_escape_is_shown_in_the_input_box_and_sent_as_pasted() {
    let mut term = full(60, 20);
    term.on_key(Key::Paste("a\x1b[2Kb".to_string()));
    let frame = term.frame().join("\n");
    assert!(frame.contains("a␛[2Kb"), "{frame}");
    assert!(!frame.contains('\x1b'), "{frame}");
    assert_eq!(
        term.on_key(Key::Enter),
        Some(Event::Line("a\x1b[2Kb".to_string()))
    );
}

fn approving(
    keys_before: &[Key],
    keys_after: Vec<Key>,
    grace: Duration,
) -> (Result<Watched, String>, Terminal<Vec<u8>>) {
    let mut term = full(60, 20);
    term.motion = false;
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    for key in keys_before {
        sender.send(key.clone()).expect("send");
    }
    let mut waiting = keys_after.into_iter();
    let mut changed = || match waiting.next() {
        Some(key) => sender.send(key).is_err(),
        None => true,
    };
    let choices = ["Yes", "Always allow Bash in this session", "No"];
    let body = ["command", "  ls"];
    let watched = term.approve(
        "Allow the Bash tool call?",
        &body,
        (0..2, 6),
        (&choices, grace),
        &mut changed,
    );
    (watched, term)
}

fn typed_key(text: &str) -> Key {
    Key::Text(text.to_string())
}

#[test]
fn keys_typed_before_an_approval_opens_never_answer_it() {
    let ahead = [typed_key("a"), typed_key("1"), Key::Enter];
    let (watched, _) = approving(&ahead, Vec::new(), Duration::ZERO);
    assert_eq!(watched, Ok(Watched::Changed));
}

#[test]
fn an_approval_ignores_keys_until_its_grace_period_is_over() {
    let early = vec![typed_key("1"), Key::Enter, Key::Down, Key::Press(18, 6)];
    let (watched, _) = approving(&[], early, Duration::from_secs(3600));
    assert_eq!(watched, Ok(Watched::Changed));
}

#[test]
fn escape_denies_an_approval_even_during_its_grace_period() {
    let (watched, _) = approving(&[], vec![Key::Escape], Duration::from_secs(3600));
    assert_eq!(watched, Ok(Watched::Closed));
}

#[test]
fn a_letter_never_answers_an_approval_while_digits_arrows_and_enter_do() {
    let (watched, _) = approving(&[], vec![typed_key("a")], Duration::ZERO);
    assert_eq!(watched, Ok(Watched::Changed));
    let (watched, _) = approving(&[], vec![typed_key("y")], Duration::ZERO);
    assert_eq!(watched, Ok(Watched::Changed));
    let (watched, _) = approving(&[], vec![typed_key("2")], Duration::ZERO);
    assert_eq!(watched, Ok(Watched::Picked(1)));
    let (watched, _) = approving(&[], vec![Key::Down, Key::Down, Key::Enter], Duration::ZERO);
    assert_eq!(watched, Ok(Watched::Picked(2)));
    let (watched, _) = approving(&[], vec![Key::Enter], Duration::ZERO);
    assert_eq!(watched, Ok(Watched::Picked(0)));
}

#[test]
fn an_ordinary_choice_list_still_answers_to_a_first_letter_at_once() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    sender.send(typed_key("n")).expect("send");
    let watched = term.watch("Proceed?", &[], &["Yes", "No"], &mut || false);
    assert_eq!(watched, Ok(Watched::Picked(1)));
}

#[test]
fn text_typed_ahead_of_an_approval_goes_to_the_input_box_and_never_answers_it() {
    let ahead = [typed_key("and "), typed_key("1"), Key::Enter];
    let early = vec![typed_key("y"), Key::Paste("es".to_string()), Key::Enter];
    let (watched, term) = approving(&ahead, early, Duration::from_secs(3600));
    assert_eq!(watched, Ok(Watched::Changed));
    assert_eq!(term.line.text, "and 1yes");
}

fn questioned(ahead: &[Key], keys: Vec<Key>, grace: Duration) -> (Filled, Terminal<Vec<u8>>) {
    let mut term = full(60, 20);
    term.motion = false;
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    for key in ahead {
        sender.send(key.clone()).expect("send");
    }
    let mut waiting = keys.into_iter();
    let mut changed = || match waiting.next() {
        Some(key) => sender.send(key).is_err(),
        None => true,
    };
    let step = Step {
        header: "Deploy".to_string(),
        title: "Deploy to production?".to_string(),
        choices: vec![
            ("Yes".to_string(), String::new()),
            ("No".to_string(), String::new()),
        ],
        field: Field::Pick,
        needs: None,
        optional: false,
    };
    let filled = term.question(vec![step], "Submit", grace, &mut changed);
    (filled.expect("question"), term)
}

#[test]
fn a_question_the_model_asks_is_guarded_like_an_approval() {
    let ahead = [typed_key("1"), Key::Enter];
    let (filled, term) = questioned(&ahead, Vec::new(), Duration::ZERO);
    assert_eq!(filled, Filled::Left);
    assert_eq!(term.line.text, "1");
    let early = vec![Key::Enter, typed_key("1")];
    let (filled, _) = questioned(&[], early, Duration::from_secs(3600));
    assert_eq!(filled, Filled::Left);
    let (filled, _) = questioned(&[], vec![typed_key("y")], Duration::ZERO);
    assert_eq!(filled, Filled::Left);
    let (filled, _) = questioned(&[], vec![Key::Enter], Duration::ZERO);
    assert_eq!(filled, Filled::Done(vec![vec!["Yes".to_string()]]));
}

#[test]
fn a_form_the_person_opened_still_answers_to_a_first_letter_at_once() {
    let mut term = full(60, 20);
    let (sender, receiver) = std::sync::mpsc::channel();
    term.keys = Some(receiver);
    sender.send(typed_key("n")).expect("send");
    let step = Step {
        header: "Keep".to_string(),
        title: "Keep it?".to_string(),
        choices: vec![
            ("Yes".to_string(), String::new()),
            ("No".to_string(), String::new()),
        ],
        field: Field::Pick,
        needs: None,
        optional: false,
    };
    let filled = term.form(vec![step], "Submit", false, &mut || false);
    assert_eq!(filled, Ok(Filled::Done(vec![vec!["No".to_string()]])));
}
