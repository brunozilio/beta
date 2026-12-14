use super::{MAX_CALLS, TURNS, hook};
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::hook::Event;

#[test]
fn a_run_of_an_agent_stops_at_its_hundredth_model_call_with_a_note() {
    let bed = Bed::default();
    let tools = bed.ctx();
    let hooks = vec![hook()];
    let asked = |calls| fired(&hooks, &tools, &Event::PreModelCall { calls }, false);
    assert!(asked(MAX_CALLS - 1).block.is_none());
    assert_eq!(asked(MAX_CALLS).block.as_deref(), Some(TURNS));
}
