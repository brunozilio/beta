use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::scratch::{CHOSEN, Scratch, WIDTH};
use crate::weights::{Matrix, RAW, Step, joined, matrix};

const EXPERTS: usize = 256;
const ROUTED: usize = EXPERTS + 1;
const SLOTS: usize = CHOSEN + 1;
const INNER: usize = 512;

pub struct Experts {
    router: Matrix,
    gate: Matrix,
    up: Matrix,
    down: Matrix,
    shared: [Matrix; 3],
}

fn pair(routed: &Matrix, shared: &Matrix, count: usize) -> Vec<u32> {
    let [format, row_bytes] = routed.layout();
    let [shared_format, shared_row_bytes] = shared.layout();
    words(&[
        format,
        row_bytes,
        routed.expert_bytes(),
        shared_format,
        shared_row_bytes,
        count,
        0,
    ])
}

impl Experts {
    pub fn open(gguf: &Gguf, device: &Device, layer: usize) -> Result<Experts, String> {
        let name = |part: &str| format!("blk.{layer}.{part}.weight");
        let load = |part: &str| matrix(gguf, device, &name(part));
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
        let route = [&s.router, &s.chosen, &s.shares];
        batch.call(
            "route",
            [[count, 1], [EXPERTS, 1]],
            &route,
            &words(&[count]),
        )?;
        let [gate, up, down] = &self.shared;
        let buffers = [
            &self.gate.data,
            &self.up.data,
            &gate.data,
            &up.data,
            &s.h,
            &s.chosen,
            &s.act,
        ];
        let shape = [[INNER / 8, count * SLOTS], [256, 1]];
        batch.call(
            "experts_up",
            shape,
            &buffers,
            &pair(&self.gate, gate, count),
        )?;
        let buffers = [
            &self.down.data,
            &down.data,
            &s.act,
            &s.chosen,
            &s.shares,
            &s.router,
            &s.branch,
        ];
        let shape = [[WIDTH / 8, count], [256, 1]];
        batch.call(
            "experts_down",
            shape,
            &buffers,
            &pair(&self.down, down, count),
        )
    }
}
