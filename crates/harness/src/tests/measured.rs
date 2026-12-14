use super::{World, ready};
use crate::log::Log;
use crate::metrics::{Stop, helped_from, turn_from};

fn turns(world: &World, id: &str) -> Vec<crate::metrics::Turn> {
    let log = Log {
        store: &world.shelf,
    };
    log.records(id).iter().filter_map(turn_from).collect()
}

#[test]
fn each_turn_leaves_a_record_of_how_it_ended_and_how_many_steps_it_took() {
    let world = World::default();
    let host = world.host();
    let mut session = ready(&host);
    world.bench.answer(
        200,
        &["{\"call\":\"look\",\"input\":{}}\n{\"output\":1}\n{\"done\":true}\n"],
    );
    world.bench.answer(
        200,
        &["{\"text\":\"checked\\nresult: it works\"}\n{\"output\":3}\n{\"done\":true}\n"],
    );
    session.send("does it work?", None).unwrap();
    let id = session.id().to_string();
    let recorded = turns(&world, &id);
    assert_eq!(recorded.len(), 1);
    assert_eq!((recorded[0].stop, recorded[0].steps), (Stop::Result, 2));
    assert_eq!((recorded[0].asked, recorded[0].planned), (0, None));
    assert_eq!(session.spend().total().calls, 2);
}

#[test]
fn a_cancelled_turn_is_recorded_as_cancelled() {
    let world = World::default();
    let host = world.host();
    let mut session = ready(&host);
    world.screen.cancel();
    session.send("hi", None).unwrap();
    let recorded = turns(&world, session.id());
    assert_eq!(recorded.len(), 1);
    assert_eq!((recorded[0].stop, recorded[0].steps), (Stop::Cancelled, 0));
}

#[test]
fn a_helper_leaves_a_record_of_the_tools_it_called() {
    let world = World::default();
    let host = world.host();
    let mut session = ready(&host);
    world.call(
        "Agent",
        r#"{"subagent_type":"scout","description":"Look around","prompt":"look"}"#,
    );
    world.call("look", "{}");
    world
        .bench
        .answer(200, &["{\"text\":\"all clear\"}\n{\"done\":true}\n"]);
    world
        .bench
        .answer(200, &["{\"text\":\"done\"}\n{\"done\":true}\n"]);
    session.send("check", None).unwrap();
    let log = Log {
        store: &world.shelf,
    };
    let records = log.records(session.id());
    let helped: Vec<_> = records.iter().filter_map(helped_from).collect();
    assert_eq!(helped.len(), 1);
    assert_eq!(helped[0].agent, "scout");
    assert_eq!((helped[0].seen.calls, helped[0].seen.steps), (1, 2));
    assert_eq!(helped[0].seen.tools, vec![("look".to_string(), 1)]);
    let scope = crate::metrics::Scope {
        since: 0,
        only: None,
    };
    let load = |_: &str| Ok(session.messages().to_vec());
    let ids = vec![session.id().to_string()];
    let metrics = crate::metrics::gather(&world.shelf, (ids, &load), &scope);
    assert_eq!((metrics.seen.calls, metrics.helpers.calls), (2, 1));
    assert_eq!(metrics.seen.turns, 1);
}
