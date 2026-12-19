use super::*;
use crate::theme::Level;

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

#[test]
fn steps_keep_the_last_three_and_count_all() {
    let mut live = Live::default();
    live.start("Explore code", "explore", "Explore code", "look");
    for step in ["a", "b", "c", "d"] {
        live.step("Explore code", step);
    }
    live.tokens("Explore code", 1500);
    let lines = live.lines(&plain(), 80);
    assert_eq!(lines[0], "✻ Explore code · 4 tool uses · 1.5k tokens · 0s");
    assert_eq!(&lines[1..], ["    b", "    c", "    d"]);
    assert_eq!(live.height(80), 4);
}

#[test]
fn several_agents_take_one_line_each_and_the_rest_are_counted() {
    let mut live = Live::default();
    for n in 1..=6 {
        let id = format!("agent-{n}");
        live.start(&id, "explore", &id, "");
        live.step(&id, "grep x");
    }
    let lines = live.lines(&plain(), 80);
    assert_eq!(lines.len(), 5);
    assert!(lines[0].starts_with("✻ agent-1 · 1 tool use"));
    assert!(lines[3].starts_with("✻ agent-4"));
    assert_eq!(lines[4], "  … +2 more agents running");
    assert_eq!(live.height(80), 5);
}

#[test]
fn long_steps_wrap_instead_of_being_cut() {
    let mut live = Live::default();
    live.start("run", "explore", "run", "");
    live.step("run", "bash(aaaa bbbb)");
    let lines = live.lines(&plain(), 16);
    assert_eq!(&lines[1..], ["    bash(aaaa", "    bbbb)"]);
    assert_eq!(live.height(16), 3);
}

#[test]
fn finish_closes_the_run_with_that_label_even_when_another_started_first() {
    let mut live = Live::default();
    live.start("one", "explore", "one", "");
    live.step("two", "read(x)");
    live.step("two", "grep(y)");
    assert_eq!(
        live.finish("two", End::Done),
        Some("Done (2 tool uses · 0 tokens · 0s)".to_string())
    );
    assert_eq!(
        live.lines(&plain(), 80)[0],
        "✻ one · 0 tool uses · 0 tokens · 0s"
    );
    live.settle();
    assert_eq!(live.finish("one", End::Done), None);
    assert!(live.lines(&plain(), 80).is_empty());
}

#[test]
fn a_finished_run_is_kept_with_what_it_said_and_how_it_ended() {
    let mut live = Live::default();
    live.start("Look", "explore", "Look", "find the proxy");
    live.said("Look", "Found ");
    live.said("Look", "it.");
    live.step("Look", "grep proxy");
    live.result("Look", true, "src/proxy.rs");
    assert_eq!(live.running(), 1);
    live.finish("Look", End::Stopped);
    assert_eq!(live.running(), 0);
    let run = live.find(1).expect("kept");
    assert_eq!(run.ended.map(|(end, _)| end), Some(End::Stopped));
    assert_eq!(
        run.entries,
        [
            Entry::Text("Found it.".to_string()),
            Entry::Step("grep proxy".to_string()),
            Entry::Result {
                ok: true,
                text: "src/proxy.rs".to_string()
            }
        ]
    );
}

#[test]
fn what_the_person_tells_a_run_is_kept_in_its_entries() {
    let mut live = Live::default();
    live.start("Look", "explore", "Look", "");
    live.told(1, "only src");
    live.told(9, "nobody");
    assert_eq!(
        live.find(1).map(|run| run.entries.clone()),
        Some(vec![Entry::Person("only src".to_string())])
    );
}

#[test]
fn a_new_run_with_a_finished_label_starts_apart_and_old_runs_are_dropped_past_the_limit() {
    let mut live = Live::default();
    live.start("Look", "explore", "Look", "");
    live.finish("Look", End::Done);
    live.start("Look", "explore", "Look", "");
    live.step("Look", "read a");
    assert_eq!(live.runs().len(), 2);
    assert!(live.runs()[0].entries.is_empty());
    for _ in 0..KEPT_RUNS {
        live.start("More", "explore", "More", "");
    }
    assert_eq!(live.runs().len(), KEPT_RUNS + 1);
    assert_eq!(live.runs()[0].serial, 2);
}
