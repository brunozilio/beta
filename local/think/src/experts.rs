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

const GROUPED: usize = 17;

fn pair(routed: &Matrix, shared: &Matrix, count: usize, shape: [usize; 2]) -> Vec<u32> {
    let [format, row_bytes] = routed.layout();
    let [shared_format, shared_row_bytes] = shared.layout();
    let [columns, outputs] = shape;
    words(&[
        format,
        row_bytes,
        routed.expert_bytes(),
        shared_format,
        shared_row_bytes,
        count,
        columns,
        outputs,
    ])
}

pub fn most_tiles(count: usize) -> usize {
    (count * SLOTS).div_ceil(32) + EXPERTS + 1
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
        match count >= GROUPED {
            true => self.grouped(batch, s, count),
            false => self.each(batch, s, count),
        }
    }

    fn single(&self, batch: &Batch, s: &Scratch) -> Result<(), String> {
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
        let values = pair(&self.gate, gate, 1, [WIDTH, INNER]);
        batch.call(
            "experts_up",
            [[INNER / 8, SLOTS], [256, 1]],
            &buffers,
            &values,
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
        let values = pair(&self.down, down, 1, [INNER, WIDTH]);
        batch.call(
            "experts_down",
            [[WIDTH / 8, 1], [256, 1]],
            &buffers,
            &values,
        )
    }

    fn each(&self, batch: &Batch, s: &Scratch, count: usize) -> Result<(), String> {
        if count == 1 {
            return self.single(batch, s);
        }
        let [gate, up, down] = &self.shared;
        let n = words(&[count]);
        batch.call(
            "experts_list",
            [[1, 1], [EXPERTS, 1]],
            &[&s.chosen, &s.list],
            &n,
        )?;
        let entries = count * CHOSEN + 1;
        let buffers = [
            &self.gate.data,
            &self.up.data,
            &gate.data,
            &up.data,
            &s.h,
            &s.list,
            &s.act,
        ];
        let values = pair(&self.gate, gate, count, [WIDTH, INNER]);
        batch.call(
            "experts_up_rows",
            [[INNER / 8, entries], [256, 1]],
            &buffers,
            &values,
        )?;
        let buffers = [&self.down.data, &down.data, &s.act, &s.list, &s.ys];
        let values = pair(&self.down, down, count, [INNER, WIDTH]);
        batch.call(
            "experts_down_rows",
            [[WIDTH / 8, entries], [256, 1]],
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

    fn grouped(&self, batch: &Batch, s: &Scratch, count: usize) -> Result<(), String> {
        let [gate, up, down] = &self.shared;
        let n = words(&[count]);
        let sort = [&s.chosen, &s.list, &s.tiles];
        batch.call("experts_sort", [[1, 1], [EXPERTS + 1, 1]], &sort, &n)?;
        let tiles = most_tiles(count);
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
        let values = pair(&self.gate, gate, count, [WIDTH, INNER]);
        batch.call(
            "experts_gemm_up",
            [[INNER / 64, tiles], [128, 1]],
            &buffers,
            &values,
        )?;
        let buffers = [
            &self.down.data,
            &down.data,
            &s.act,
            &s.list,
            &s.tiles,
            &s.ys,
        ];
        let values = pair(&self.down, down, count, [INNER, WIDTH]);
        batch.call(
            "experts_gemm_down",
            [[WIDTH / 64, tiles], [128, 1]],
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
