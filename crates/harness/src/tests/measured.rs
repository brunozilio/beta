use super::{World, ready};
use crate::log::Log;
use crate::metrics::{Stop, turn_from};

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
