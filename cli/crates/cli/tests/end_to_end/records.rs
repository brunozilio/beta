use super::{BYPASS, World, with_app};
use ::commands::handle;
use builtin::metrics::{Stop, helped_from, turn_from};

#[test]
fn each_turn_and_each_helper_leave_a_record_beside_the_calls() {
    let world = World::default();
    let id = with_app(&world, BYPASS, true, |app| {
        handle(app, "demo agents").unwrap();
        app.session.id().to_string()
    });
    let store = builtin::store::kept(&world.disk, "/home");
    let records = store.records(&id);
    let turns: Vec<_> = records.iter().filter_map(turn_from).collect();
    assert_eq!(turns.len(), 1);
    assert_eq!((turns[0].stop, turns[0].steps), (Stop::Done, 2));
    let helped: Vec<_> = records.iter().filter_map(helped_from).collect();
    assert_eq!(helped.len(), 1);
    assert_eq!(helped[0].agent, "explore");
    assert_eq!(store.placed(&id).as_deref(), Some("/work"));
    let main = store
        .calls(&id)
        .iter()
        .filter(|call| call.part == "main")
        .count();
    assert_eq!(main, 2);
}
