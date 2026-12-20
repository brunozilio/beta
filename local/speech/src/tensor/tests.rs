use super::{Machine, wide};

#[test]
fn rows_are_kept_at_a_multiple_of_eight() {
    assert_eq!([wide(1), wide(8), wide(9)], [8, 8, 16]);
}

#[cfg(target_os = "macos")]
#[test]
fn values_come_back_without_the_padding() {
    let machine = Machine::open().unwrap();
    let values: Vec<f32> = (0..30u8).map(f32::from).collect();
    let tensor = machine.tensor(&values, 3, 10).unwrap();
    assert_eq!(tensor.read(), Ok(values));
    assert!(machine.tensor(&[1.0], 2, 2).is_err());
    assert!(machine.tensor(&[], 0, 2).is_err());
}

#[cfg(target_os = "macos")]
#[test]
fn a_buffer_no_longer_used_is_used_again() {
    let machine = Machine::open().unwrap();
    let run = machine.run().unwrap();
    drop(run.blank(4, 4).unwrap());
    assert_eq!(
        machine.shelf.borrow().values().map(Vec::len).sum::<usize>(),
        1
    );
    let _held = run.blank(5, 8).unwrap();
    assert_eq!(
        machine.shelf.borrow().values().map(Vec::len).sum::<usize>(),
        0
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn another_system_says_what_it_needs() {
    assert!(Machine::open().err().unwrap().contains("Mac"));
}
