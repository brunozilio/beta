use crate::ask::Link;
use crate::run::{Control, Job, run};
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Attempt, Block, Cache, Calls, Config, Decision, Message, Output, Past, Tool, ToolCtx};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use testkit::{Bench, Lines, Memory, Screen, Shelf, Unsigned, said};

const PATIENCE: Duration = Duration::from_millis(300);

struct Meet<'a> {
    name: &'static str,
    read_only: bool,
    arrived: &'a AtomicUsize,
}

impl Tool for Meet<'_> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn description(&self) -> &'static str {
        "Waits a moment for another call"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        self.arrived.fetch_add(1, Ordering::SeqCst);
        let started = Instant::now();
        while started.elapsed() < PATIENCE {
            if self.arrived.load(Ordering::SeqCst) >= 2 {
                return Ok("together".to_string());
            }
            thread::sleep(Duration::from_millis(1));
        }
        Ok("alone".to_string())
    }
}

struct Turns<'a>(Meet<'a>);

impl Tool for Turns<'_> {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn description(&self) -> &'static str {
        self.0.description()
    }

    fn schema(&self) -> Schema {
        self.0.schema()
    }

    fn read_only(&self) -> bool {
        self.0.read_only()
    }

    fn one_at_a_time(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.0.run(ctx, args)
    }
}

struct Script;

impl Tool for Script {
    fn name(&self) -> &'static str {
        "script"
    }

    fn description(&self) -> &'static str {
        "Calls other tools"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn calls_tools(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        Err("alone".to_string())
    }

    fn run_calling(
        &self,
        _ctx: &ToolCtx,
        _args: &Value,
        calls: &dyn Calls,
    ) -> Result<Output, String> {
        let names: Vec<&str> = calls.tools().iter().map(|tool| tool.name()).collect();
        let empty = || Value::Object(Vec::new());
        let asked = [
            ("meet".to_string(), empty()),
            ("script".to_string(), empty()),
            ("meet".to_string(), empty()),
        ];
        let said: Vec<String> = calls
            .call(&asked)
            .into_iter()
            .map(|outcome| outcome.unwrap_or_else(Output::from).text)
            .collect();
        Ok(Output::from(format!(
            "{} | {}",
            names.join(","),
            said.join(" | ")
        )))
    }
}

struct Echo;

impl Tool for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }

    fn description(&self) -> &'static str {
        "Says its arguments back"
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![optional("said", Schema::String, "What to say")])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        Ok(args.to_json())
    }
}

#[derive(Default)]
struct Open {
    past: Vec<String>,
    note: Option<&'static str>,
    groups: Option<Vec<Vec<usize>>>,
    asked: Vec<usize>,
    args: Option<Value>,
    judged: Vec<String>,
    replaced: Option<&'static str>,
    heard: Vec<String>,
    shown: Vec<String>,
}

impl Control for Open {
    fn rewrite(&mut self, _attempt: &Attempt) -> Option<Value> {
        self.args.clone()
    }

    fn judge(&mut self, attempt: &Attempt) -> Decision {
        self.judged.push(attempt.args.to_json());
        Decision::Allow
    }

    fn result(&mut self, _past: &Past, _text: &str) -> Option<String> {
        self.replaced.map(str::to_string)
    }

    fn groups(&mut self, calls: &[Attempt]) -> Option<Vec<Vec<usize>>> {
        self.asked.push(calls.len());
        self.groups.clone()
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        self.heard.push(text.to_string());
        let noted = self.note.filter(|_| past.tool == "meet");
        self.past.push(past.tool);
        noted.map(str::to_string)
    }

    fn stopping(&mut self, _text: &str) -> Option<String> {
        None
    }

    fn turn(&mut self, _made: usize) -> Result<(), String> {
        Ok(())
    }
}

fn played(tools: &[&dyn Tool], calls: &[&str]) -> (Vec<(String, String)>, Vec<String>) {
    played_with(tools, calls, Open::default())
}

fn played_with(
    tools: &[&dyn Tool],
    calls: &[&str],
    open: Open,
) -> (Vec<(String, String)>, Vec<String>) {
    let (results, open) = controlled(tools, calls, open);
    (results, open.past)
}

fn controlled(
    tools: &[&dyn Tool],
    calls: &[&str],
    mut open: Open,
) -> (Vec<(String, String)>, Open) {
    let bench = Bench::default();
    let lines: Vec<String> = calls
        .iter()
        .map(|name| format!("{{\"call\":\"{name}\",\"input\":{{}}}}\n"))
        .collect();
    let mut answer: Vec<&str> = lines.iter().map(String::as_str).collect();
    answer.push("{\"done\":true}\n");
    bench.answer(200, &answer);
    bench.answer(200, &["{\"text\":\"done\"}\n{\"done\":true}\n"]);
    let (ctx, disk, screen) = (bench.ctx(), Memory::default(), Screen::default());
    let tool_ctx = ToolCtx {
        root: "/work",
        agent: "main",
        files: &disk,
        shell: &disk,
        front: &screen,
        http: &bench,
        clock: &bench,
        random: &bench,
        vault: &Shelf::default(),
        core: None,
    };
    let job = Job {
        link: Link {
            provider: &Lines,
            credentials: &Unsigned,
            ctx: &ctx,
            model: None,
            shape: None,
        },
        model: "model-1",
        system: "Help.",
        effort: "medium",
        max_tokens: 1000,
        conversation: "c1",
        cache: Cache::Long,
        tools,
        ctx: &tool_ctx,
    };
    let mut messages = vec![said("go")];
    run(
        &job,
        &Mutex::new(Config::default()),
        &mut messages,
        &mut open,
    )
    .unwrap();
    open.shown = screen.calls();
    (results(&messages[2]), open)
}

fn results(message: &Message) -> Vec<(String, String)> {
    let each = |block: &Block| match block {
        Block::ToolResult { id, content, .. } => Some((id.clone(), content.clone())),
        _ => None,
    };
    message.blocks.iter().filter_map(each).collect()
}

#[test]
fn calls_that_only_read_run_at_the_same_time_and_are_recorded_in_order() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let (results, past) = played(&[&meet], &["meet", "meet"]);
    let said: Vec<&str> = results.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(said, vec!["together", "together"]);
    assert_eq!(past, vec!["meet", "meet"]);
}

#[test]
fn a_batch_with_a_call_that_changes_things_runs_one_call_at_a_time() {
    let arrived = AtomicUsize::new(0);
    let read = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let write = Meet {
        name: "meet_write",
        read_only: false,
        arrived: &arrived,
    };
    let (results, _) = played(&[&read, &write], &["meet", "meet_write"]);
    assert_eq!(results[0].1, "alone");
}

#[test]
fn an_unknown_tool_in_a_batch_is_reported_without_stopping_the_others() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let (results, _) = played(&[&meet], &["meet", "nothing"]);
    assert_eq!(results[0].1, "alone");
    assert!(results[1].1.contains("there is no tool named nothing"));
}

#[test]
fn a_script_calls_tools_through_the_same_path_and_never_itself() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let (results, past) = played(&[&meet, &Script], &["script"]);
    assert_eq!(
        results[0].1,
        "meet | together | a script cannot start another script; call the tools it needs directly | together"
    );
    assert_eq!(past, vec!["meet", "meet", "script"]);
}

#[test]
fn each_call_a_script_makes_is_shown_under_its_own_name() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let (_, open) = controlled(&[&meet, &Script], &["script"], Open::default());
    assert_eq!(open.shown, ["script", "meet", "meet"]);
}

#[test]
fn a_script_gets_each_call_without_its_note_and_its_own_result_carries_the_note_once() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let open = Open {
        note: Some("written by others"),
        ..Open::default()
    };
    let (results, _) = played_with(&[&meet, &Script], &["script"], open);
    assert_eq!(
        results[0].1,
        "meet | together | a script cannot start another script; call the tools it needs directly | together\n\nwritten by others"
    );
}

#[test]
fn a_script_never_runs_beside_other_calls() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let (results, _) = played(&[&meet, &Script], &["meet", "script"]);
    assert_eq!(results[0].1, "alone");
}

fn turns(arrived: &AtomicUsize) -> Turns<'_> {
    Turns(Meet {
        name: "turns",
        read_only: true,
        arrived,
    })
}

#[test]
fn a_tool_that_runs_one_at_a_time_waits_for_its_own_earlier_call_whoever_groups_them() {
    for groups in [
        None,
        Some(vec![vec![0, 1]]),
        Some(vec![vec![1, 0]]),
        Some(vec![vec![1], vec![0]]),
    ] {
        let arrived = AtomicUsize::new(0);
        let turns = turns(&arrived);
        let open = Open {
            groups: groups.clone(),
            ..Open::default()
        };
        let (results, open) = controlled(&[&turns], &["turns", "turns"], open);
        let said: Vec<&str> = results.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(said, vec!["alone", "together"], "{groups:?}");
        assert_eq!(open.past, vec!["turns", "turns"]);
    }
}

#[test]
fn a_tool_that_runs_one_at_a_time_still_runs_beside_the_others() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let (results, _) = played(&[&turns(&arrived), &meet], &["turns", "meet"]);
    let said: Vec<&str> = results.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(said, vec!["together", "together"]);
}

fn writers(arrived: &AtomicUsize) -> Meet<'_> {
    Meet {
        name: "meet_write",
        read_only: false,
        arrived,
    }
}

#[test]
fn without_an_answer_the_runtime_asks_once_per_reply_and_keeps_its_own_grouping() {
    let arrived = AtomicUsize::new(0);
    let write = writers(&arrived);
    let (results, open) = controlled(&[&write], &["meet_write", "meet_write"], Open::default());
    assert_eq!(open.asked, vec![2]);
    assert_eq!(results[0].1, "alone");
}

#[test]
fn a_controls_groups_run_calls_that_change_things_together() {
    let arrived = AtomicUsize::new(0);
    let write = writers(&arrived);
    let open = Open {
        groups: Some(vec![vec![1, 0]]),
        ..Open::default()
    };
    let (results, open) = controlled(&[&write], &["meet_write", "meet_write"], open);
    let said: Vec<&str> = results.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(said, vec!["together", "together"]);
    assert_eq!(open.past.len(), 2);
}

#[test]
fn groups_that_miss_a_call_are_ignored_for_the_runtimes_own() {
    let arrived = AtomicUsize::new(0);
    let write = writers(&arrived);
    let open = Open {
        groups: Some(vec![vec![0], vec![0]]),
        ..Open::default()
    };
    let (results, _) = controlled(&[&write], &["meet_write", "meet_write"], open);
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].1, "alone");
}

#[test]
fn a_script_grouped_with_another_call_still_runs_alone() {
    let arrived = AtomicUsize::new(0);
    let meet = Meet {
        name: "meet",
        read_only: true,
        arrived: &arrived,
    };
    let open = Open {
        groups: Some(vec![vec![0, 1]]),
        ..Open::default()
    };
    let (results, _) = controlled(&[&meet, &Script], &["meet", "script"], open);
    assert!(results[1].1.starts_with("meet | "));
}

#[test]
fn rewritten_arguments_are_judged_and_run_in_place_of_the_models() {
    let open = Open {
        args: Some(json::parse(r#"{"said":"hooked"}"#).unwrap()),
        ..Open::default()
    };
    let (results, open) = controlled(&[&Echo], &["echo"], open);
    assert_eq!(results[0].1, r#"{"said":"hooked"}"#);
    assert_eq!(open.judged, vec![r#"{"said":"hooked"}"#.to_string()]);
}

#[test]
fn rewritten_arguments_that_break_the_schema_refuse_the_call() {
    let open = Open {
        args: Some(json::parse(r#"{"said":3}"#).unwrap()),
        ..Open::default()
    };
    let (results, _) = controlled(&[&Echo], &["echo"], open);
    assert!(
        results[0]
            .1
            .starts_with("a hook changed the arguments of echo")
    );
}

#[test]
fn a_replaced_result_is_what_the_model_and_the_after_notes_get() {
    let open = Open {
        replaced: Some("[redacted]"),
        ..Open::default()
    };
    let (results, open) = controlled(&[&Echo], &["echo"], open);
    assert_eq!(results[0].1, "[redacted]");
    assert_eq!(open.heard, vec!["[redacted]".to_string()]);
}
