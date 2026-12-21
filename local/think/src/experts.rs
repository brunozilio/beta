use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::scratch::{CHOSEN, Scratch, WIDTH};
use crate::weights::{Matrix, Planes, RAW, Step, joined, planes};

const EXPERTS: usize = 256;
const ROUTED: usize = EXPERTS + 1;
const SLOTS: usize = CHOSEN + 1;
const INNER: usize = 512;

pub struct Experts {
    router: Matrix,
    gate: Planes,
    up: Planes,
    down: Planes,
    shared: [Planes; 3],
}

pub fn most_tiles(count: usize) -> usize {
    (count * SLOTS).div_ceil(16) + (count * CHOSEN).min(EXPERTS) + 1
}

impl Experts {
    pub fn open(gguf: &Gguf, device: &Device, layer: usize) -> Result<Experts, String> {
        let name = |part: &str| format!("blk.{layer}.{part}.weight");
        let load = |part: &str| planes(gguf, device, &name(part));
        let router = [name("ffn_gate_inp"), name("ffn_gate_inp_shexp")];
        Ok(Experts {
            router: joined(gguf, device, &[&router[0], &router[1]])?,
            gate: load("ffn_gate_exps")?,
            up: load("ffn_up_exps")?,
            down: load("ffn_down_exps")?,
            shared: [
                load("ffn_gate_shexp")?,
                load("ffn_up_shexp")?,
                load("ffn_down_shexp")?,
            ],
        })
    }

    pub fn run(&self, batch: &Batch, s: &Scratch, count: usize) -> Result<(), String> {
        let step = Step {
            x: &s.h,
            y: &s.router,
            count,
            x_stride: WIDTH,
            y_stride: ROUTED,
            mode: RAW,
            skip: 0,
        };
        self.router.apply(batch, &step, ROUTED)?;
        let n = words(&[count]);
        let route = [&s.router, &s.chosen, &s.shares];
        batch.call("route", [[count, 1], [EXPERTS, 1]], &route, &n)?;
        let sort = [&s.chosen, &s.list, &s.tiles];
        batch.call("experts_sort", [[1, 1], [EXPERTS + 1, 1]], &sort, &n)?;
        let tiles = most_tiles(count);
        let [gate, up, down] = &self.shared;
        let buffers = [
            &self.gate.data,
            &self.up.data,
            &gate.data,
            &up.data,
            &s.h,
            &s.list,
            &s.tiles,
            &s.act,
        ];
        let values = words(&[self.gate.format, count]);
        batch.call("moe_up", [[INNER / 32, tiles], [256, 1]], &buffers, &values)?;
        let buffers = [
            &self.down.data,
            &down.data,
            &s.act,
            &s.list,
            &s.tiles,
            &s.ys,
        ];
        let values = words(&[self.down.format, count]);
        batch.call(
            "moe_down",
            [[WIDTH / 32, tiles], [256, 1]],
            &buffers,
            &values,
        )?;
        let buffers = [&s.ys, &s.shares, &s.router, &s.branch];
        batch.call(
            "experts_combine",
            [[WIDTH / 256, count], [256, 1]],
            &buffers,
            &n,
        )
    }
}
