use super::hooked::{Log, nothing};
use super::{World, parts, result};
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

fn opened<'a>(host: &'a Host<'a>, parts: Parts) -> Session<'a> {
    let mut session = Session::open(parts, host).unwrap();
    let key = [("key".to_string(), "sk-test".to_string())];
    session.connect("lines", &key).unwrap();
    session.set_model("lines:m1").unwrap();
    session
}

fn helping(carrier: Carrier) -> Parts {
    let mut parts = parts();
    parts.agents.push(Box::new(carrier));
    parts
}

fn leading(carrier: Carrier) -> Parts {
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

#[test]
fn an_agent_that_names_another_providers_model_is_refused_with_what_to_do() {
    let world = World::default();
    let host = world.host();
    let carrier = Carrier {
        model: Some("listed:big"),
        ..Carrier::default()
    };
    let mut session = opened(&host, helping(carrier));
    world.call("Agent", HANDED);
    world.done();
    session.send("hand it over", None).unwrap();
    let (text, failed) = result(&session, 2);
    assert!(failed && text.contains("of another provider"));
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
