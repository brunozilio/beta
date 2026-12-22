use super::hooked::{Log, nothing};
use super::{World, parts, result, signins, tokens};
use crate::{Host, Parts, Session};
use sdk::Agent;
use sdk::hook::Hook;

#[derive(Default)]
struct Carrier {
    model: Option<&'static str>,
    effort: Option<&'static str>,
    skills: Option<Vec<&'static str>>,
    subagents: Option<Vec<&'static str>>,
    hooks: Vec<Box<dyn Hook>>,
}

impl Agent for Carrier {
    fn name(&self) -> &str {
        "carrier"
    }

    fn description(&self) -> &str {
        "Carries its own instances"
    }

    fn instructions(&self) -> &str {
        "You carry your own model."
    }

    fn effort(&self) -> Option<&str> {
        self.effort
    }

    fn model(&self) -> Option<&str> {
        self.model
    }

    fn skills(&self) -> Option<Vec<&str>> {
        self.skills.clone()
    }

    fn subagents(&self) -> Option<Vec<&str>> {
        self.subagents.clone()
    }

    fn hooks(&self) -> &[Box<dyn Hook>] {
        &self.hooks
    }
}

fn opened<'a>(host: &'a Host<'a>, parts: Parts<'a>) -> Session<'a> {
    let mut session = Session::open(parts, host).unwrap();
    crate::tests::keyed();
    session.set_model("lines:m1").unwrap();
    session
}

fn helping(carrier: Carrier) -> Parts<'static> {
    let mut parts = parts();
    parts.agents.push(Box::new(carrier));
    parts
}

fn leading(carrier: Carrier) -> Parts<'static> {
    let mut parts = parts();
    parts.agents[0] = Box::new(carrier);
    parts
}

const HANDED: &str = r#"{"description":"carry","prompt":"carry it","subagent_type":"carrier"}"#;

#[test]
fn a_subagent_that_names_a_model_runs_on_it_with_its_own_effort() {
    let world = World::default();
    let host = world.host();
    let carrier = Carrier {
        model: Some("lines:m2"),
        effort: Some("high"),
        ..Carrier::default()
    };
    let mut session = opened(&host, helping(carrier));
    world.call("Agent", HANDED);
    world.done();
    world.done();
    session.send("hand it over", None).unwrap();
    let handed = &world.bench.requests()[1];
    assert!(handed.contains("\"model\":\"m2\"") && handed.contains("\"effort\":\"high\""));
    assert!(world.bench.requests()[0].contains("\"model\":\"m1\""));
}

fn abroad() -> Parts<'static> {
    helping(Carrier {
        model: Some("listed:m2"),
        ..Carrier::default()
    })
}

#[test]
fn an_agent_on_a_provider_that_is_not_connected_is_refused_with_what_to_do() {
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, abroad());
    world.call("Agent", HANDED);
    world.done();
    session.send("hand it over", None).unwrap();
    let (text, failed) = result(&session, 2);
    assert!(failed && text.contains("listed is not connected"), "{text}");
}

#[test]
fn a_sign_in_renewed_while_an_agent_runs_on_another_provider_is_kept_and_its_models_listed_once() {
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, abroad());
    signins().sign("listed", tokens("old", "again"));
    world.call("Agent", HANDED);
    world.bench.reply(200, "{}");
    world.bench.answer(401, &["expired"]);
    world.bench.reply(200, "fresh");
    world.done();
    world.done();
    session.send("hand it over", None).unwrap();
    let (text, failed) = result(&session, 2);
    assert!(!failed && text.contains("done"), "{text}");
    let kept = signins().get("listed").unwrap();
    assert_eq!(kept.access_token(), "fresh");
    world.call("Agent", HANDED);
    world.done();
    world.done();
    session.send("and again", None).unwrap();
    assert!(!result(&session, 6).1);
}

#[test]
fn the_main_agents_subagents_and_skills_are_the_only_ones_it_is_offered() {
    let world = World::default();
    let host = world.host();
    let carrier = Carrier {
        subagents: Some(vec!["scout"]),
        skills: Some(Vec::new()),
        ..Carrier::default()
    };
    let mut session = opened(&host, leading(carrier));
    world.done();
    session.send("hi", None).unwrap();
    let sent = &world.bench.requests()[0];
    assert!(sent.contains("scout") && !sent.contains("critic"));
    assert!(!sent.contains("\"Skill\"") && !sent.contains("tidy"));
}

#[test]
fn an_agents_own_hooks_hold_for_its_work_after_the_sessions() {
    let log = Log::default();
    let carrier = Carrier {
        hooks: vec![log.hook("mine", "PreToolUse", nothing)],
        ..Carrier::default()
    };
    let mut parts = helping(carrier);
    parts.hooks = vec![
        log.hook("watch", "PreToolUse", nothing),
        Box::new(super::Moded("PreToolUse")),
    ];
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, parts);
    world.call("Agent", HANDED);
    world.call("look", "{}");
    world.done();
    world.done();
    session.send("hand it over", None).unwrap();
    assert_eq!(
        log.seen(),
        vec![
            "watch:PreToolUseAgent",
            "watch:PreToolUselook",
            "mine:PreToolUselook"
        ]
    );
}

fn guarded(log: &Log) -> Parts<'static> {
    helping(Carrier {
        hooks: vec![log.hook("mine", "PreToolUse", nothing)],
        ..Carrier::default()
    })
}

#[test]
fn an_agent_a_hook_runs_keeps_its_own_hooks() {
    let log = Log::default();
    let mut parts = guarded(&log);
    parts.hooks.push(log.hook("review", "Stop", |ctx, _| {
        ctx.core.agent("carrier", "check it")?;
        Ok(sdk::hook::HookResult::default())
    }));
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, parts);
    world.done();
    world.call("look", "{}");
    world.done();
    session.send("finish", None).unwrap();
    assert_eq!(log.seen(), vec!["review:Stop", "mine:PreToolUselook"]);
}

#[test]
fn an_assignment_finds_the_agents_own_hooks_by_its_name_whatever_the_thread_is_called() {
    let log = Log::default();
    let world = World::default();
    let host = world.host();
    let mut session = opened(&host, guarded(&log));
    let assignment = |thread: &str, agent: &str| crate::Assignment {
        thread: thread.to_string(),
        agent: agent.to_string(),
        label: "Carry".to_string(),
        prompt: "carry it".to_string(),
        ..crate::Assignment::default()
    };
    world.call("look", "{}");
    world.done();
    let apart = assignment("bg_7", "carrier");
    session.assign(&world.screen, apart).unwrap();
    assert_eq!(log.seen(), vec!["mine:PreToolUselook"]);
    world.call("look", "{}");
    world.done();
    let other = assignment("carrier-9", "scout");
    session.assign(&world.screen, other).unwrap();
    assert_eq!(log.seen(), vec!["mine:PreToolUselook"]);
}

#[test]
fn a_skill_another_agent_loaded_lifts_no_ask_for_an_agent_not_offered_it() {
    let world = World::default();
    let host = world.host();
    let carrier = Carrier {
        skills: Some(Vec::new()),
        ..Carrier::default()
    };
    let mut session = opened(&host, helping(carrier));
    super::moded(&session, "careful");
    world.call("Skill", r#"{"skill":"tidy"}"#);
    world.call("note", r#"{"path":"a.md"}"#);
    world.call("Agent", HANDED);
    world.call("note", r#"{"path":"b.md"}"#);
    world.done();
    world.done();
    session.send("tidy up", None).unwrap();
    assert_eq!(result(&session, 4), ("noted".to_string(), false));
    assert_eq!(
        world.screen.approvals().len(),
        1,
        "{:?}",
        world.screen.approvals()
    );
    assert!(world.screen.approvals()[0].starts_with("note"));
}
