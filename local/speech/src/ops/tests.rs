#![cfg(target_os = "macos")]

use super::{joined, layer_norm, leaky, mix, pad};
use crate::tensor::{Machine, Run, Tensor};

fn ran(values: &[f32], rows: usize, work: impl Fn(&Run, &Tensor) -> Tensor) -> Vec<f32> {
    let machine = Machine::open().unwrap();
    let x = machine.tensor(values, rows, values.len() / rows).unwrap();
    let run = machine.run().unwrap();
    let y = work(&run, &x);
    run.finish().unwrap();
    y.read().unwrap()
}

#[test]
fn padding_puts_silence_before_and_after() {
    let y = ran(&[1.0, 2.0], 2, |run, x| pad(run, x, 1, 4).unwrap());
    assert_eq!(y, [0.0, 1.0, 2.0, 0.0]);
}

#[test]
fn rows_are_gathered_by_index() {
    let y = ran(&[1.0, 2.0, 3.0, 4.0], 2, |run, x| {
        let index = run.machine().index(&[1, 1, 0]).unwrap();
        joined(run, &[(x, &index), (x, &index)], 3).unwrap()
    });
    assert_eq!(
        y,
        [3.0, 4.0, 3.0, 4.0, 3.0, 4.0, 3.0, 4.0, 1.0, 2.0, 1.0, 2.0]
    );
}

#[test]
fn a_mix_weighs_each_side() {
    let y = ran(&[1.0, 2.0], 1, |run, x| {
        mix(run, (2.0, x), (-1.0, x), 1).unwrap()
    });
    assert_eq!(y, [1.0, 2.0]);
}

#[test]
fn a_leaky_bend_only_shrinks_what_is_below_zero() {
    let y = ran(&[4.0, -4.0], 1, |run, x| leaky(run, x, 0.25).unwrap());
    assert_eq!(y, [4.0, -1.0]);
}

#[test]
fn a_normalized_row_has_no_mean() {
    let y = ran(&[1.0, 3.0], 1, |run, x| {
        let one = run.machine().raw(&[1.0; 8]).unwrap();
        let zero = run.machine().raw(&[0.0; 8]).unwrap();
        layer_norm(run, x, (&one, &zero), 0.0).unwrap()
    });
    assert!(
        (y[0] + 1.0).abs() < 1e-5 && (y[1] - 1.0).abs() < 1e-5,
        "{y:?}"
    );
}
