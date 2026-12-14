use super::stop;
use crate::metrics::Stop;
use sdk::hook::Ending;

#[test]
fn a_turn_stops_as_its_ending_and_its_last_marked_line_say() {
    let limit = "the call limit was reached";
    assert_eq!(stop(&Ending::Failed("x"), limit), Stop::Error);
    assert_eq!(stop(&Ending::Cancelled, limit), Stop::Cancelled);
    assert_eq!(stop(&Ending::Answered(limit), limit), Stop::Limit);
    assert_eq!(
        stop(&Ending::Answered("ok\nresult: done"), limit),
        Stop::Result
    );
    assert_eq!(stop(&Ending::Answered("all good"), limit), Stop::Done);
}
