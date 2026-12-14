use super::{Control, Job, Outcome, Ran, run};
use crate::ask::{Answered, Link};
use json::Value;
use json::schema::{Schema, required};
use sdk::{
    Answer, Attempt, Block, Cache, Config, Decision, Kind, Message, Past, Tool, ToolCtx, Turn,
    Usage,
};
use std::sync::Mutex;
use testkit::{Bench, Lines, Memory, Screen, Shelf, said};

struct Shout;

impl Tool for Shout {
    fn name(&self) -> &'static str {
        "shout"
    }

    fn description(&self) -> &'static str {
        "Repeats a word in capitals"
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required("word", Schema::String, "The word")])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let word = sdk::tool::text(args, "word")?;
        if word == "boom" {
            return Err("boom is not a word to shout".to_string());
        }
        Ok(word.to_uppercase())
    }
}

#[derive(Default)]
struct Rules {
    decision: Option<Decision>,
    always: Vec<String>,
    past: Vec<Past>,
    keep_going: Vec<String>,
    turns: Option<usize>,
    spent: Vec<Result<Usage, Kind>>,
    ran: Vec<(String, bool)>,
    stepped: Vec<usize>,
    closing: Option<String>,
}

impl Control for Rules {
    fn judge(&mut self, attempt: &Attempt) -> Decision {
        if self.always.iter().any(|tool| tool == attempt.tool) {
            return Decision::Allow;
        }
        self.decision.clone().unwrap_or(Decision::Allow)
    }

    fn always(&mut self, tool: &str) {
        self.always.push(tool.to_string());
    }

    fn after(&mut self, past: Past, _text: &str) -> Option<String> {
        self.past.push(past);
        None
    }

    fn stopping(&mut self, _text: &str) -> Option<String> {
        self.keep_going.pop()
    }

    fn turn(&mut self, made: usize) -> Result<(), String> {
        match self.turns {
            Some(limit) if made >= limit => Err("too many turns".to_string()),
            _ => Ok(()),
        }
    }

    fn spent(&mut self, _started_ms: i64, _turn: &Turn, answered: &Answered) {
        let usage = answered.reply.as_ref().map(|reply| reply.usage.clone());
        self.spent.push(usage.map_err(|refusal| refusal.kind));
    }

    fn ran(&mut self, ran: &Ran) {
        self.ran.push((ran.tool.to_string(), ran.ok));
    }

    fn stepped(&mut self, messages: &[Message]) {
        self.stepped.push(messages.len());
    }

    fn closing(&mut self) -> Option<String> {
        self.closing.clone()
    }
}

const CALL: &str = "{\"call\":\"shout\",\"input\":{\"word\":\"hi\"}}\n{\"done\":true}\n";
const DONE: &str = "{\"text\":\"done\"}\n{\"output\":5}\n{\"done\":true}\n";

fn job<'a>(
    ctx: &'a sdk::Ctx<'a>,
    tool_ctx: &'a ToolCtx<'a>,
    conversation: &'a str,
    cache: Cache,
) -> Job<'a> {
    Job {
        link: Link {
            provider: &Lines,
            ctx,
            model: None,
            shape: None,
        },
        model: "model-1",
        system: "Help.",
        effort: "medium",
        max_tokens: 1000,
        conversation,
        cache,
        tools: &[&Shout],
        ctx: tool_ctx,
    }
}

fn ran(bench: &Bench, screen: &Screen, rules: &mut Rules) -> (Outcome, Vec<Message>) {
    let ctx = bench.ctx();
    let disk = Memory::default();
    let tool_ctx = ToolCtx {
        root: "/work",
        agent: "main",
        files: &disk,
        shell: &disk,
        front: screen,
        http: bench,
        clock: bench,
        random: bench,
        vault: &Shelf::default(),
        core: None,
    };
    let job = job(&ctx, &tool_ctx, "c1", Cache::Long);
    let mut messages = vec![said("hello")];
    let outcome = run(&job, &Mutex::new(Config::default()), &mut messages, rules).unwrap();
    (outcome, messages)
}

fn result_of(messages: &[Message], at: usize) -> (String, bool) {
    match &messages[at].blocks[0] {
        Block::ToolResult {
            content, is_error, ..
        } => (content.clone(), *is_error),
        other => panic!("expected a tool result, found {other:?}"),
    }
}

#[test]
fn every_turn_names_its_cache_lifetime_and_its_conversation_as_the_cache_key() {
    let bench = Bench::default();
    let ctx = bench.ctx();
    let disk = Memory::default();
    let tool_ctx = ToolCtx {
        root: "/work",
        agent: "main",
        files: &disk,
        shell: &disk,
        front: &Screen::default(),
        http: &bench,
        clock: &bench,
        random: &bench,
        vault: &Shelf::default(),
        core: None,
    };
    let turn = job(&ctx, &tool_ctx, "c1", Cache::Short).turn(&[]);
    assert_eq!(turn.cache(), Cache::Short);
    let key = turn.intent.and_then(|intent| intent.key);
    assert_eq!(key.as_deref(), Some("c1"));
}

#[test]
fn a_turn_without_a_conversation_names_no_cache_key() {
    let bench = Bench::default();
    let ctx = bench.ctx();
    let disk = Memory::default();
    let tool_ctx = ToolCtx {
        root: "/work",
        agent: "main",
        files: &disk,
        shell: &disk,
        front: &Screen::default(),
        http: &bench,
        clock: &bench,
        random: &bench,
        vault: &Shelf::default(),
        core: None,
    };
    let turn = job(&ctx, &tool_ctx, "", Cache::None).turn(&[]);
    assert_eq!(turn.cache(), Cache::None);
    assert!(turn.intent.and_then(|intent| intent.key).is_none());
}

#[test]
fn a_tool_call_runs_and_its_result_goes_back_to_the_model() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    let screen = Screen::default();
    let mut rules = Rules::default();
    let (outcome, messages) = ran(&bench, &screen, &mut rules);
    assert_eq!(outcome.text, "done");
    assert_eq!(outcome.output, 5);
    assert_eq!(messages.len(), 4);
    assert_eq!(result_of(&messages, 2), ("HI".to_string(), false));
    assert_eq!(rules.past.len(), 1);
    assert_eq!(screen.results(), vec!["shout:true:HI"]);
    let output = |each: &Result<Usage, Kind>| each.as_ref().ok().and_then(|usage| usage.output);
    let outputs: Vec<Option<u64>> = rules.spent.iter().map(output).collect();
    assert_eq!(outputs, vec![None, Some(5)]);
    assert_eq!(rules.ran, vec![("shout".to_string(), true)]);
    assert!(bench.requests()[0].contains("shout"));
}

#[test]
fn a_closing_note_ends_the_last_tool_result_of_the_step() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    let mut rules = Rules {
        closing: Some("[meter] turn 1".to_string()),
        ..Rules::default()
    };
    let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
    assert_eq!(
        result_of(&messages, 2),
        ("HI\n\n[meter] turn 1".to_string(), false)
    );
}

#[test]
fn every_finished_step_is_handed_over_before_the_next_model_call() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    bench.answer(200, &[DONE]);
    let mut rules = Rules {
        keep_going: vec!["check it".to_string()],
        ..Rules::default()
    };
    let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
    assert_eq!(messages.len(), 8);
    assert_eq!(rules.stepped, vec![3, 5, 6, 8]);
}

#[test]
fn a_refused_model_call_is_reported_before_the_run_fails() {
    let bench = Bench::default();
    bench.answer(400, &["bad request"]);
    let ctx = bench.ctx();
    let disk = Memory::default();
    let screen = Screen::default();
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
    let mut rules = Rules::default();
    let config = Mutex::new(Config::default());
    let job = job(&ctx, &tool_ctx, "c1", Cache::Long);
    assert!(run(&job, &config, &mut vec![said("hi")], &mut rules).is_err());
    assert_eq!(rules.spent, vec![Err(Kind::Provider)]);
}

#[test]
fn a_denied_call_tells_the_model_why_and_does_not_run() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    let mut rules = Rules {
        decision: Some(Decision::Deny("plan first".to_string())),
        ..Rules::default()
    };
    let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
    assert_eq!(result_of(&messages, 2), ("plan first".to_string(), true));
    assert!(!rules.past[0].ok);
}

#[test]
fn asking_respects_no_and_remembers_always() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[CALL]);
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    let screen = Screen::default();
    screen.answer(Answer::No);
    screen.answer(Answer::Always);
    let mut rules = Rules {
        decision: Some(Decision::Ask),
        ..Rules::default()
    };
    let (_, messages) = ran(&bench, &screen, &mut rules);
    assert!(result_of(&messages, 2).1);
    assert_eq!(result_of(&messages, 4), ("HI".to_string(), false));
    assert_eq!(result_of(&messages, 6), ("HI".to_string(), false));
    assert_eq!(rules.always, vec!["shout"]);
}

#[test]
fn with_no_one_to_ask_a_call_that_needs_approval_is_refused_without_asking() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    let screen = Screen::default();
    screen.leave();
    screen.answer(Answer::Yes);
    let mut rules = Rules {
        decision: Some(Decision::Ask),
        ..Rules::default()
    };
    let (_, messages) = ran(&bench, &screen, &mut rules);
    let (text, failed) = result_of(&messages, 2);
    assert!(failed && text.contains("no one can give it"), "{text}");
}

#[test]
fn unknown_tools_and_bad_arguments_come_back_as_errors_the_model_can_fix() {
    let bench = Bench::default();
    bench.answer(200, &["{\"call\":\"sing\"}\n{\"done\":true}\n"]);
    bench.answer(
        200,
        &["{\"call\":\"shout\",\"input\":{\"word\":3}}\n{\"done\":true}\n"],
    );
    bench.answer(
        200,
        &["{\"call\":\"shout\",\"input\":{\"word\":\"boom\"}}\n{\"done\":true}\n"],
    );
    bench.answer(200, &[DONE]);
    let (_, messages) = ran(&bench, &Screen::default(), &mut Rules::default());
    let unknown = result_of(&messages, 2);
    assert!(unknown.1 && unknown.0.contains("use one of: shout"));
    let invalid = result_of(&messages, 4);
    assert!(invalid.1 && invalid.0.contains("arguments of shout are invalid"));
    assert_eq!(
        result_of(&messages, 6),
        ("boom is not a word to shout".to_string(), true)
    );
}

#[test]
fn a_stop_check_can_send_the_model_back_to_work() {
    let bench = Bench::default();
    bench.answer(200, &[DONE]);
    bench.answer(200, &[DONE]);
    let mut rules = Rules {
        keep_going: vec!["run the tests first".to_string()],
        ..Rules::default()
    };
    let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
    assert_eq!(messages.len(), 4);
    assert_eq!(
        messages[2].blocks,
        vec![Block::Reminder("run the tests first".to_string())]
    );
}

#[test]
fn cancelling_before_a_call_answers_it_and_ends_the_run() {
    let bench = Bench::default();
    bench.answer(200, &["{\"text\":\"wait\"}\n", CALL]);
    let screen = Screen::default();
    screen.cancel_after_shows(1);
    let (outcome, messages) = ran(&bench, &screen, &mut Rules::default());
    assert!(outcome.cancelled);
    assert_eq!(bench.requests().len(), 1);
    assert!(messages.len() <= 3);
}

#[test]
fn the_run_ends_with_the_controls_note_once_it_refuses_another_turn() {
    let bench = Bench::default();
    bench.answer(200, &[CALL]);
    bench.answer(200, &[CALL]);
    bench.answer(200, &[DONE]);
    let screen = Screen::default();
    let mut rules = Rules {
        turns: Some(2),
        ..Rules::default()
    };
    let (outcome, messages) = ran(&bench, &screen, &mut rules);
    assert_eq!(outcome.text, "too many turns");
    assert_eq!(bench.requests().len(), 2);
    assert_eq!(messages.len(), 5);
    assert_eq!(screen.notes(), vec!["too many turns".to_string()]);
}

#[test]
fn turns_sent_back_by_the_stop_check_count_toward_the_limit() {
    let bench = Bench::default();
    bench.answer(200, &[DONE]);
    bench.answer(200, &[DONE]);
    bench.answer(200, &[DONE]);
    let mut rules = Rules {
        keep_going: vec!["again".to_string(), "again".to_string()],
        turns: Some(2),
        ..Rules::default()
    };
    let (outcome, _) = ran(&bench, &Screen::default(), &mut rules);
    assert_eq!(outcome.text, "too many turns");
    assert_eq!(bench.requests().len(), 2);
}

#[test]
fn a_refused_answer_is_dropped_and_said_to_the_person() {
    let bench = Bench::default();
    bench.answer(
        200,
        &["{\"text\":\"half\"}\n{\"refused\":true}\n{\"done\":true}\n"],
    );
    let screen = Screen::default();
    let (outcome, messages) = ran(&bench, &screen, &mut Rules::default());
    assert_eq!(messages.len(), 1);
    assert!(outcome.text.contains("The provider refused the answer"));
    assert_eq!(screen.notes(), vec![outcome.text.clone()]);
    assert_eq!(bench.requests().len(), 1);
}

#[test]
fn an_answer_with_no_words_and_no_calls_is_said_to_the_person() {
    let bench = Bench::default();
    bench.answer(200, &["{\"output\":0}\n{\"done\":true}\n"]);
    let screen = Screen::default();
    let (outcome, _) = ran(&bench, &screen, &mut Rules::default());
    assert_eq!(outcome.text, "");
    assert_eq!(
        screen.notes(),
        vec!["The model ended its turn without a word; ask it to go on.".to_string()]
    );
}
