use super::{DIM, Draft, INNER, Layer, RANK, READ, ROWS, Rows, SHARED, WIDTH};
use crate::gpu::{Batch, words};
use crate::top::{KEPT, Ranked, Top};
use crate::weights::{Matrix, RAW, ROUNDED, Step};
use apple::gpu::Buffer;

const QKV: usize = WIDTH + 2 * SHARED * DIM;

struct Linear<'a> {
    x: &'a Buffer,
    y: &'a Buffer,
    sides: [usize; 2],
}

fn apply(
    batch: &Batch,
    matrix: &Matrix,
    linear: Linear,
    rows: [usize; 2],
    mode: usize,
) -> Result<(), String> {
    let [count, skip] = rows;
    let step = Step {
        x: linear.x,
        y: linear.y,
        count,
        x_stride: linear.sides[0],
        y_stride: linear.sides[1],
        mode,
        skip,
    };
    matrix.apply(batch, &step, linear.sides[1])
}

fn linear<'a>(x: &'a Buffer, y: &'a Buffer, sides: [usize; 2]) -> Linear<'a> {
    Linear { x, y, sides }
}

fn norm(batch: &Batch, buffers: [&Buffer; 3], rows: [usize; 2]) -> Result<(), String> {
    let [count, first] = rows;
    let [x, weight, out] = buffers;
    batch.call(
        "draft_norm",
        [[count, 1], [256, 1]],
        &[x, weight, out],
        &words(&[WIDTH, first]),
    )
}

fn conv(batch: &Batch, buffers: [&Buffer; 5], stage: usize) -> Result<(), String> {
    let shape = [[WIDTH / 256, ROWS], [256, 1]];
    batch.call("draft_conv", shape, &buffers, &words(&[stage, stage]))
}

fn attend(
    batch: &Batch,
    layer: &Layer,
    r: &Rows,
    inverse: &Buffer,
    position: usize,
) -> Result<(), String> {
    let at = words(&[position]);
    let heads = [
        &r.qkv,
        &layer.query_norm,
        &layer.key_norm,
        inverse,
        &r.q,
        &r.k,
        &r.values,
    ];
    batch.call(
        "draft_heads",
        [[16 + 2 * SHARED, ROWS], [DIM, 1]],
        &heads,
        &at,
    )?;
    let attend = [
        &r.q,
        &r.k,
        &r.values,
        &layer.keys,
        &layer.values,
        &r.attended,
    ];
    batch.call("draft_attend", [[16, ROWS], [256, 1]], &attend, &at)
}

fn rounded(
    batch: &Batch,
    matrix: &Matrix,
    x: &Buffer,
    y: &Buffer,
    sides: [usize; 2],
) -> Result<(), String> {
    apply(batch, matrix, linear(x, y, sides), [ROWS, 0], ROUNDED)
}

fn attention_half(
    batch: &Batch,
    layer: &Layer,
    r: &Rows,
    inverse: &Buffer,
    position: usize,
) -> Result<(), String> {
    norm(batch, [&r.h, &layer.input_norm, &r.n], [ROWS, 0])?;
    rounded(batch, &layer.attend_dynamic, &r.n, &r.dynamic, [WIDTH, 512])?;
    conv(
        batch,
        [&r.n, &r.dynamic, &layer.attend_base, &r.h, &r.conv],
        0,
    )?;
    rounded(batch, &layer.qkv, &r.conv, &r.qkv, [WIDTH, QKV])?;
    attend(batch, layer, r, inverse, position)?;
    rounded(batch, &layer.out, &r.attended, &r.out, [WIDTH, WIDTH])?;
    conv(
        batch,
        [&r.out, &r.dynamic, &layer.attend_base, &r.h, &r.kept],
        1,
    )
}

fn feed_half(batch: &Batch, layer: &Layer, r: &Rows) -> Result<(), String> {
    norm(batch, [&r.kept, &layer.post_norm, &r.n], [ROWS, 0])?;
    rounded(batch, &layer.mlp_dynamic, &r.n, &r.dynamic, [WIDTH, 512])?;
    conv(batch, [&r.n, &r.dynamic, &layer.mlp_base, &r.h, &r.conv], 0)?;
    rounded(batch, &layer.gate, &r.conv, &r.gate, [WIDTH, INNER])?;
    rounded(batch, &layer.up, &r.conv, &r.up, [WIDTH, INNER])?;
    let shape = [[ROWS * INNER / 256, 1], [256, 1]];
    batch.call(
        "draft_swiglu",
        shape,
        &[&r.gate, &r.up, &r.act],
        &words(&[INNER]),
    )?;
    rounded(batch, &layer.down, &r.act, &r.out, [INNER, WIDTH])?;
    conv(
        batch,
        [&r.out, &r.dynamic, &layer.mlp_base, &r.kept, &r.h],
        1,
    )
}

impl Draft {
    pub fn commit(
        &self,
        batch: &Batch,
        read: &Buffer,
        rows: usize,
        position: usize,
    ) -> Result<(), String> {
        let r = &self.rows;
        let all = [rows, 0];
        apply(
            batch,
            &self.fc,
            linear(read, &r.context, [READ, WIDTH]),
            all,
            ROUNDED,
        )?;
        norm(batch, [&r.context, &self.hidden_norm, &r.normed], all)?;
        let kv = 2 * SHARED * DIM;
        for layer in &self.layers {
            apply(
                batch,
                &layer.kv,
                linear(&r.normed, &r.kv, [WIDTH, kv]),
                all,
                ROUNDED,
            )?;
            let ring = [
                &r.kv,
                &layer.key_norm,
                &self.inverse,
                &layer.keys,
                &layer.values,
            ];
            batch.call(
                "draft_ring",
                [[2 * SHARED, rows], [DIM, 1]],
                &ring,
                &words(&[position]),
            )?;
        }
        Ok(())
    }

    pub fn propose(
        &self,
        batch: &Batch,
        output: &Matrix,
        position: usize,
        vocabulary: usize,
    ) -> Result<(), String> {
        let r = &self.rows;
        for layer in &self.layers {
            attention_half(batch, layer, r, &self.inverse, position)?;
            feed_half(batch, layer, r)?;
        }
        let ahead = [ROWS - 1, 1];
        norm(batch, [&r.h, &self.norm, &r.last], ahead)?;
        apply(
            batch,
            &self.head,
            linear(&r.last, &r.logits, [WIDTH, vocabulary]),
            ahead,
            RAW,
        )?;
        apply(
            batch,
            &self.selector,
            linear(&r.last, &r.picked, [WIDTH, RANK]),
            ahead,
            ROUNDED,
        )?;
        self.top
            .run(batch, &r.logits, [ROWS - 1, vocabulary, vocabulary])?;
        let [_, padded] = output.layout();
        let buffers = [&output.data, &r.last, self.top.ranked()];
        let values = words(&[WIDTH, padded, KEPT, ahead[1]]);
        batch.call(
            "draft_rescore",
            [[KEPT, ROWS - 1], [32, 1]],
            &buffers,
            &values,
        )
    }

    pub fn read(&self) -> Result<(Vec<Ranked>, Vec<f32>), String> {
        let mut ranked = Top::split(&self.top.read(ROWS - 1)?);
        let order = |a: &(f32, u32), b: &(f32, u32)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
        ranked.iter_mut().for_each(|row| row.sort_by(order));
        let picked = self.rows.picked.read((ROWS - 1) * RANK)?;
        Ok((ranked, picked))
    }
}
