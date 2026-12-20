use crate::tensor::{Run, Tensor, wide};
use apple::gpu::Work;

pub const LANES: usize = 32;
const BLOCK: usize = 256;
const CELLS: usize = 256;

pub fn words(values: &[usize]) -> Vec<u32> {
    values.iter().map(|value| *value as u32).collect()
}

pub fn over(kernel: &str, rows: usize, columns: usize) -> Work<'_> {
    Work {
        kernel,
        groups: [wide(columns).div_ceil(LANES), rows.div_ceil(8)],
        threads: [LANES, 8],
    }
}

pub fn pad(run: &Run, x: &Tensor, front: usize, total: usize) -> Result<Tensor, String> {
    let y = run.blank(total, x.columns)?;
    let values = words(&[x.rows, x.columns, front, total]);
    run.call(over("pad", total, x.columns), &[x, &y], &values)?;
    Ok(y)
}

pub fn joined(run: &Run, parts: &[(&Tensor, &Tensor)], rows: usize) -> Result<Tensor, String> {
    let columns = parts.iter().map(|(part, _)| part.columns).sum();
    let y = run.blank(rows, columns)?;
    let mut offset = 0;
    for (part, index) in parts {
        let values = words(&[rows, part.columns, offset, columns]);
        let across = part.columns + 8;
        run.call(over("gather", rows, across), &[part, index, &y], &values)?;
        offset += part.columns;
    }
    Ok(y)
}

pub fn mix(
    run: &Run,
    first: (f32, &Tensor),
    second: (f32, &Tensor),
    rows: usize,
) -> Result<Tensor, String> {
    let (a, b) = (first.1, second.1);
    if a.columns != b.columns || a.rows < rows || b.rows < rows {
        return Err("two tensors of different shapes cannot be added".to_string());
    }
    let y = run.blank(rows, a.columns)?;
    let values = [
        rows as u32,
        a.columns as u32,
        first.0.to_bits(),
        second.0.to_bits(),
    ];
    run.call(over("mix_rows", rows, a.columns), &[a, b, &y], &values)?;
    Ok(y)
}

fn bent(run: &Run, x: &Tensor, kind: u32, slope: f32) -> Result<Tensor, String> {
    let y = run.blank(x.rows, x.columns)?;
    let values = [x.rows as u32, x.columns as u32, kind, slope.to_bits()];
    run.call(over("bend", x.rows, x.columns), &[x, &y], &values)?;
    Ok(y)
}

pub fn leaky(run: &Run, x: &Tensor, slope: f32) -> Result<Tensor, String> {
    bent(run, x, 0, slope)
}

pub fn gelu(run: &Run, x: &Tensor) -> Result<Tensor, String> {
    bent(run, x, 1, 0.0)
}

pub fn silu(run: &Run, x: &Tensor) -> Result<Tensor, String> {
    bent(run, x, 2, 0.0)
}

pub fn layer_norm(
    run: &Run,
    x: &Tensor,
    by: (&Tensor, &Tensor),
    least: f32,
) -> Result<Tensor, String> {
    let y = run.blank(x.rows, x.columns)?;
    let work = Work {
        kernel: "layer_norm",
        groups: [x.rows, 1],
        threads: [LANES, 1],
    };
    let values = [x.rows as u32, x.columns as u32, least.to_bits()];
    run.call(work, &[x, by.0, by.1, &y], &values)?;
    Ok(y)
}

pub fn styled(run: &Run, x: &Tensor, style: &Tensor, snake: bool) -> Result<Tensor, String> {
    let blocks = x.rows.div_ceil(BLOCK);
    let stats = run.blank(blocks, 2 * wide(x.columns))?;
    let whole = run.blank(1, 2 * wide(x.columns))?;
    let y = run.blank(x.rows, x.columns)?;
    let values = words(&[x.rows, x.columns, usize::from(snake)]);
    let measure = over("measure_blocks", blocks, x.columns);
    run.call(measure, &[x, &stats], &values)?;
    let reduce = Work {
        kernel: "measure_columns",
        groups: [wide(x.columns).div_ceil(LANES), 1],
        threads: [LANES, 1],
    };
    run.call(reduce, &[&stats, &whole], &values)?;
    let apply = over("apply_style", x.rows, x.columns);
    run.call(apply, &[x, &whole, style, &y], &values)?;
    Ok(y)
}

pub fn attention(run: &Run, asked: [&Tensor; 3], heads: usize) -> Result<Tensor, String> {
    let [q, k, v] = asked;
    let y = run.blank(q.rows, q.columns)?;
    let work = Work {
        kernel: "attention",
        groups: [heads, q.rows],
        threads: [LANES, 1],
    };
    run.call(work, &[q, k, v, &y], &words(&[q.rows, q.columns, heads]))?;
    Ok(y)
}

pub fn recurrent(run: &Run, ways: [(&Tensor, &Tensor); 2]) -> Result<Tensor, String> {
    let [(ahead, ahead_by), (back, back_by)] = ways;
    let y = run.blank(ahead.rows, 2 * CELLS)?;
    let work = Work {
        kernel: "lstm",
        groups: [2, 1],
        threads: [CELLS, 1],
    };
    let buffers = [ahead, back, ahead_by, back_by, &y];
    run.call(work, &buffers, &words(&[ahead.rows]))?;
    Ok(y)
}

#[cfg(test)]
mod tests;
