use crate::gguf::{Gguf, Piece};
use crate::gpu::{Batch, Device, words};
use crate::model::Fold;
use crate::numbers::four_nl;
use crate::scratch::{CHUNK, Scratch, WIDE, WIDTH};
use crate::weights::{Matrix, ROUNDED, Step, matrix, values, vector};
use apple::gpu::Buffer;

const HEADS: usize = 16;
const ROW: usize = 128;
const REACH: usize = 9;
const END: u32 = 248_044;

pub struct Ple {
    table: Piece,
    multipliers: [u64; 3],
    offsets: Vec<u64>,
    sizes: Vec<u64>,
    key: Matrix,
    value: Matrix,
    norms: [Buffer; 3],
    taps: Buffer,
}

fn whole_list(gguf: &Gguf, key: &str) -> Result<Vec<u64>, String> {
    let list = gguf.meta(key).and_then(|meta| meta.list());
    let list = list.ok_or_else(|| format!("the model file lacks {key}; download it again"))?;
    list.iter()
        .map(|item| item.whole().and_then(|value| u64::try_from(value).ok()))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("the model file holds a broken {key}; download it again"))
}

pub fn rows(tokens: &[u32], at: usize, multipliers: [u64; 3], heads: (&[u64], &[u64])) -> Vec<u64> {
    let mut context = [u64::from(tokens.get(at).copied().unwrap_or(END)); 3];
    let mut cut = false;
    for (back, slot) in context.iter_mut().enumerate().skip(1) {
        let before = at
            .checked_sub(back)
            .and_then(|index| tokens.get(index))
            .copied();
        cut = cut || before.is_none_or(|token| token == END);
        *slot = u64::from(if cut { END } else { before.unwrap_or(END) });
    }
    let two = (context[0] * multipliers[0]) ^ (context[1] * multipliers[1]);
    let three = two ^ (context[2] * multipliers[2]);
    let (offsets, sizes) = heads;
    (0..HEADS)
        .map(|head| {
            let mixed = if head < HEADS / 2 { two } else { three };
            let size = sizes.get(head).copied().unwrap_or(1).max(1);
            mixed % size + offsets.get(head).copied().unwrap_or(0)
        })
        .collect()
}

impl Ple {
    pub fn open(gguf: &Gguf, device: &Device) -> Result<Ple, String> {
        let multipliers = whole_list(gguf, "qwen4exp.ple.layer_multipliers")?;
        let [a, b, c] = multipliers[..] else {
            return Err("the model file holds a broken hash; download it again".to_string());
        };
        let name = |part: &str| format!("blk.1.{part}.weight");
        Ok(Ple {
            table: gguf.piece("per_layer_token_embd.weight")?.clone(),
            multipliers: [a, b, c],
            offsets: whole_list(gguf, "qwen4exp.ple.head_offsets")?,
            sizes: whole_list(gguf, "qwen4exp.ple.head_vocab_sizes")?,
            key: matrix(gguf, device, &name("ple_key"))?,
            value: matrix(gguf, device, &name("ple_value"))?,
            norms: [
                vector(gguf, device, &name("ple_norm_key"))?,
                vector(gguf, device, &name("ple_norm_query"))?,
                vector(gguf, device, &name("ple_norm_conv"))?,
            ],
            taps: device.floats(&values(gguf, &name("ple_conv1d"), 0..WIDE)?)?,
        })
    }

    pub fn gather(
        &self,
        gguf: &Gguf,
        tokens: &[u32],
        first: usize,
        parents: &[Option<usize>],
    ) -> Result<Vec<f32>, String> {
        let count = tokens.len() - first;
        let row_bytes = self.table.kind.row_bytes(ROW);
        let mut found = Vec::with_capacity(count * WIDTH);
        let mut bytes = vec![0; row_bytes];
        for at in first..first + count {
            let heads = (self.offsets.as_slice(), self.sizes.as_slice());
            let line = lineage(tokens, first, at, parents);
            for row in rows(&line, line.len() - 1, self.multipliers, heads) {
                gguf.read(&self.table, row as usize * row_bytes, &mut bytes)?;
                found.extend(four_nl(&bytes));
            }
        }
        Ok(found)
    }

    pub fn run(
        &self,
        batch: &Batch,
        s: &Scratch,
        history: &Buffer,
        at: [usize; 3],
    ) -> Result<(), String> {
        let [count, speculative, branched] = at;
        let step = |y, width| Step {
            x: &s.found,
            y,
            count,
            x_stride: WIDTH,
            y_stride: width,
            mode: ROUNDED,
            skip: 0,
        };
        self.key.apply(batch, &step(&s.keys, WIDE), WIDE)?;
        self.value.apply(batch, &step(&s.shared, WIDTH), WIDTH)?;
        let [key, query, conv] = &self.norms;
        let gate = [
            &s.keys, &s.shared, &s.x, key, query, conv, &s.gated, history,
        ];
        batch.call("ple_gate", [[4, count], [256, 1]], &gate, &words(&[count]))?;
        let mix = [&s.x, &s.gated, history, &self.taps, &s.tree];
        batch.call(
            "ple_conv",
            [[WIDE / 256, 1], [256, 1]],
            &mix,
            &words(&[count, if speculative == 0 { count } else { 0 }, branched]),
        )
    }

    pub fn settle(
        &self,
        batch: &Batch,
        s: &Scratch,
        history: &Buffer,
        fold: &Fold,
    ) -> Result<(), String> {
        batch.call(
            "ple_shift",
            [[WIDE / 256, 1], [256, 1]],
            &[history, &s.path],
            &words(&[fold.kept, usize::from(fold.moved)]),
        )
    }
}

fn lineage(tokens: &[u32], first: usize, at: usize, parents: &[Option<usize>]) -> Vec<u32> {
    let mut line = Vec::with_capacity(3);
    let mut row = Some(at - first);
    while let Some(index) = row.filter(|_| line.len() < 3) {
        line.push(tokens[first + index]);
        row = match parents.get(index) {
            Some(parent) => *parent,
            None => index.checked_sub(1),
        };
    }
    let mut before = first;
    while line.len() < 3 && before > 0 {
        before -= 1;
        line.push(tokens[before]);
    }
    line.reverse();
    line
}

pub fn history(device: &Device) -> Result<Buffer, String> {
    device.zeros((REACH + CHUNK) * WIDE)
}

#[cfg(test)]
mod tests;
