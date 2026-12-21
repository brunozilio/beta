use super::{FLOATS, HELD, Matrix, RAW, Step};
use crate::gpu::Device;

fn noise(count: usize, seed: u64) -> Vec<f32> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state >> 40) % 2048) as f32 / 1024.0 - 1.0
        })
        .collect()
}

#[test]
fn a_float_matrix_of_few_rows_matches_the_host_product() -> Result<(), String> {
    let device = Device::open()?;
    let outputs = 257;
    for count in [1, 9, 16, 17] {
        let weights = noise(outputs * HELD, 7);
        let x = noise(count * HELD, 11);
        let matrix = Matrix {
            data: device.floats(&weights)?,
            format: FLOATS,
            columns: HELD,
            row_bytes: HELD * 4,
            expert_bytes: 0,
            room: None,
            plane: 0,
        };
        let (input, output) = (device.floats(&x)?, device.zeros(count * outputs)?);
        let step = Step {
            x: &input,
            y: &output,
            count,
            x_stride: HELD,
            y_stride: outputs,
            mode: RAW,
            skip: 0,
        };
        let batch = device.batch()?;
        matrix.apply(&batch, &step, outputs)?;
        batch.finish()?;
        let found = output.read(count * outputs)?;
        for (index, value) in found.iter().enumerate() {
            let (row, column) = (index / outputs, index % outputs);
            let weight = &weights[column * HELD..(column + 1) * HELD];
            let input = &x[row * HELD..(row + 1) * HELD];
            let expected: f32 = weight.iter().zip(input).map(|(w, x)| w * x).sum();
            assert!((value - expected).abs() < 1e-2, "{row} {column}");
        }
    }
    Ok(())
}
