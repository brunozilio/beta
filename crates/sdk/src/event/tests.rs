use super::State;

#[test]
fn state_gives_back_only_the_type_it_holds() {
    let mut state = State::new(3_u32);
    assert_eq!(state.get_mut::<u32>().copied(), Ok(3));
    assert!(state.get_mut::<String>().is_err());
}
