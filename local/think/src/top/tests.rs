use super::{KEPT, Top, ranking};
use crate::gpu::Device;

fn rows(width: usize, count: usize) -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    (0..width * count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state >> 40) % 4096) as f32 / 64.0
        })
        .collect()
}

#[test]
fn the_gpu_keeps_the_same_best_choices_as_the_host() -> Result<(), String> {
    let device = Device::open()?;
    for width in [100, 95_744, 248_320] {
        let values = rows(width, 3);
        let logits = device.floats(&values)?;
        let top = Top::open(&device, 3, width)?;
        let batch = device.batch()?;
        top.run(&batch, &logits, [3, width, width])?;
        batch.finish()?;
        let found = Top::split(&top.read(3)?);
        for (index, row) in values.chunks(width).enumerate() {
            assert_eq!(found.get(index), Some(&ranking(row)));
        }
        assert_eq!(found.first().map(Vec::len), Some(KEPT.min(width)));
    }
    Ok(())
}
