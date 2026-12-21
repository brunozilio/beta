use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::scratch::{STREAMS, Scratch, WIDE, WIDTH};
use crate::weights::{FEW, Matrix, ROUNDED, SQUEEZED, Step, matrix, tiled, values, vector};
use apple::gpu::Buffer;

const LOW: usize = 256;

pub struct Mix {
    norm: Buffer,
    down: Matrix,
    up: Matrix,
    tiles: Matrix,
    inject: Option<Buffer>,
}

impl Mix {
    pub fn open(gguf: &Gguf, device: &Device, prefix: &str) -> Result<Mix, String> {
        let head = prefix == "output_hc";
        let down = match head {
            true => format!("{prefix}_down.weight"),
            false => format!("{prefix}_down_inject.weight"),
        };
        let inject = match head {
            true => None,
            false => Some(device.floats(&values(gguf, &down, LOW..LOW + STREAMS)?)?),
        };
        Ok(Mix {
            norm: vector(gguf, device, &format!("{prefix}_norm.weight"))?,
            down: tiled(gguf, device, &down)?,
            up: matrix(gguf, device, &format!("{prefix}_up.weight"))?,
            tiles: tiled(gguf, device, &format!("{prefix}_up.weight"))?,
            inject,
        })
    }

    pub fn run(
        &self,
        batch: &Batch,
        s: &Scratch,
        count: usize,
        pending: bool,
    ) -> Result<(), String> {
        let inject = self.inject.as_ref().unwrap_or(&self.norm);
        let flags = words(&[usize::from(self.inject.is_some()), usize::from(pending)]);
        let buffers = [
            &s.x,
            &self.norm,
            inject,
            &s.y,
            &s.weights,
            &s.branch,
            &s.mixing,
            &s.arrivals,
        ];
        batch.call("mix_norm", [[STREAMS, count], [256, 1]], &buffers, &flags)?;
        let step = Step {
            x: &s.y,
            y: &s.low,
            count,
            x_stride: WIDE,
            y_stride: LOW,
            mode: SQUEEZED,
            skip: 0,
        };
        self.down.apply(batch, &step, LOW)?;
        match count <= FEW {
            true => self.rows(batch, s, count),
            false => self.tiles(batch, s, count),
        }
    }

    fn rows(&self, batch: &Batch, s: &Scratch, count: usize) -> Result<(), String> {
        let [format, row_bytes] = self.up.layout();
        let values = words(&[count, format, row_bytes]);
        let buffers = [&self.up.data, &s.low, &s.y, &s.h];
        batch.call("mix_up", [[WIDTH / 8, 1], [256, 1]], &buffers, &values)
    }

    fn tiles(&self, batch: &Batch, s: &Scratch, count: usize) -> Result<(), String> {
        let up = Step {
            x: &s.low,
            y: &s.up,
            count,
            x_stride: LOW,
            y_stride: WIDE,
            mode: ROUNDED,
            skip: 0,
        };
        self.tiles.apply(batch, &up, WIDE)?;
        let shape = [[WIDTH.div_ceil(256), count], [256, 1]];
        let buffers = [&s.y, &s.up, &s.h];
        batch.call("mix_out", shape, &buffers, &words(&[count]))
    }
}

pub fn combine(batch: &Batch, s: &Scratch, count: usize) -> Result<(), String> {
    let shape = [[WIDTH.div_ceil(256), count], [256, 1]];
    batch.call(
        "combine",
        shape,
        &[&s.x, &s.branch, &s.weights],
        &words(&[count]),
    )
}
