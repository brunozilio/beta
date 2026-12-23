use super::Seat;

#[test]
fn a_seat_says_what_its_computer_can_do_and_an_older_viewer_offers_nothing() {
    let seat = Seat {
        computes: true,
        browses: true,
        ..Seat::default()
    };
    assert_eq!(Seat::read(&seat.value()), Some(seat));
    let older = json::parse(r#"{"holds":true,"echoes":true}"#).unwrap();
    let read = Seat::read(&older).unwrap();
    assert!(!read.computes && !read.browses);
}
