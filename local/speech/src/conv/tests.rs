#![cfg(target_os = "macos")]

use super::{Conv, Layout, Step};
use crate::tensor::Machine;

const ROWS: usize = 70;

fn value(at: usize) -> f32 {
    ((at * 37 % 101) as f32 - 50.0) / 50.0
}

fn close(found: &[f32], wanted: &[f32]) {
    assert_eq!(found.len(), wanted.len());
    for (at, (one, two)) in found.iter().zip(wanted).enumerate() {
        assert!((one - two).abs() < 1e-3, "{at}: {one} instead of {two}");
    }
}

fn by_hand(x: &[f32], weight: &[f32], sides: [usize; 3], dilation: usize) -> Vec<f32> {
    let [outputs, inputs, width] = sides;
    let front = (width - 1) * dilation / 2;
    let mut y = vec![0.5; ROWS * outputs];
    for (at, sum) in y.iter_mut().enumerate() {
        for tap in 0..width {
            let row = (at / outputs + tap * dilation).checked_sub(front);
            let Some(row) = row.filter(|row| *row < ROWS) else {
                continue;
            };
            let held = &weight[(at % outputs * inputs) * width..];
            *sum += (0..inputs)
                .map(|input| held[input * width + tap] * x[row * inputs + input])
                .sum::<f32>();
        }
    }
    y
}

#[test]
fn a_layer_matches_the_sum_done_by_hand() {
    let machine = Machine::open().unwrap();
    for (sides, dilation) in [([20, 12, 3], 1), ([33, 9, 7], 3), ([5, 5, 1], 1)] {
        let weight: Vec<f32> = (0..sides.iter().product()).map(value).collect();
        let values: Vec<f32> = (0..ROWS * sides[1]).map(|at| value(at * 3 + 1)).collect();
        let bias = vec![0.5; sides[0]];
        let conv = Conv::made(&machine, (&weight, &sides), &bias, Layout::Plain).unwrap();
        let x = machine.tensor(&values, ROWS, sides[1]).unwrap();
        let run = machine.run().unwrap();
        let y = conv.same(&run, &x, dilation).unwrap();
        run.finish().unwrap();
        close(
            &y.read().unwrap(),
            &by_hand(&values, &weight, sides, dilation),
        );
    }
}

#[test]
fn a_spread_layer_writes_each_row_over_its_neighbours() {
    let machine = Machine::open().unwrap();
    let taps = [1.0, 2.0, 3.0, 4.0];
    let conv = Conv::made(&machine, (&taps, &[1, 1, 4]), &[], Layout::Turned).unwrap();
    let x = machine.tensor(&[1.0, 10.0], 2, 1).unwrap();
    let run = machine.run().unwrap();
    let step = Step {
        stride: 2,
        padding: 1,
        rows: 4,
    };
    let y = conv.spread(&run, &x, step).unwrap();
    run.finish().unwrap();
    close(&y.read().unwrap(), &[2.0, 13.0, 24.0, 30.0]);
}

#[test]
fn a_layer_refuses_what_it_does_not_fit() {
    let machine = Machine::open().unwrap();
    let conv = Conv::made(&machine, (&[1.0, 1.0], &[1, 2]), &[], Layout::Plain).unwrap();
    let x = machine.tensor(&[1.0, 2.0, 3.0], 1, 3).unwrap();
    let run = machine.run().unwrap();
    assert!(conv.same(&run, &x, 1).is_err());
    assert!(Conv::made(&machine, (&[1.0], &[1, 1]), &[0.0, 0.0], Layout::Plain).is_err());
}
