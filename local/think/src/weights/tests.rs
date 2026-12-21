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

fn half(value: f32) -> [u8; 2] {
    let bits = value.to_bits();
    let exponent = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    let mantissa = (bits >> 13) & 0x3FF;
    let sign = (bits >> 16) & 0x8000;
    ((sign | ((exponent as u32) << 10) | mantissa) as u16).to_le_bytes()
}

#[test]
fn each_drafted_choice_is_scored_again_from_its_whole_row() -> Result<(), String> {
    let device = Device::open()?;
    let (rows, columns, kept) = (130, 64, 4);
    let codes = noise(rows * columns, 3);
    let scales: Vec<f32> = (0..rows * 2)
        .map(|i| (i % 7) as f32 / 8.0 + 0.125)
        .collect();
    let mut bytes = Vec::with_capacity(rows * 68);
    for (block, scale) in codes.chunks(32).zip(&scales) {
        bytes.extend_from_slice(&half(*scale));
        bytes.extend(block.iter().map(|code| ((code * 100.0) as i8) as u8));
    }
    let padded = rows.div_ceil(64) * 64;
    let mut tiled = device.bytes(padded * columns + padded * columns / 16)?;
    super::tiles::tiles(&bytes, rows, columns, tiled.bytes());
    let last = noise(2 * columns, 9);
    let tokens = [3u32, 129, 64, u32::MAX, 0, 77, 128, 1];
    let pairs: Vec<f32> = tokens
        .iter()
        .flat_map(|token| [0.0, f32::from_bits(*token)])
        .collect();
    let ranked = device.floats(&pairs)?;
    let x = device.floats(&last)?;
    let batch = device.batch()?;
    let values = crate::gpu::words(&[columns, padded, kept, 0]);
    batch.call(
        "draft_rescore",
        [[kept, 2], [32, 1]],
        &[&tiled, &x, &ranked],
        &values,
    )?;
    batch.finish()?;
    let found = ranked.read(pairs.len())?;
    for (index, token) in tokens.iter().enumerate() {
        let row = &last[(index / kept) * columns..(index / kept + 1) * columns];
        let expected: f32 = match *token {
            u32::MAX => 0.0,
            token => (0..columns / 32)
                .map(|group| {
                    let block = &bytes[(token as usize * 2 + group) * 34..][..34];
                    let scale = scales[token as usize * 2 + group];
                    let dot: f32 = (0..32)
                        .map(|e| f32::from(block[2 + e] as i8) * row[group * 32 + e])
                        .sum();
                    scale * dot
                })
                .sum(),
        };
        assert!((found[index * 2] - expected).abs() < 1e-2, "{index}");
    }
    Ok(())
}
