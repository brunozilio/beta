const CONTEXT: usize = 3;
const MAX_EDITS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Keep,
    Delete,
    Insert,
}

struct Line<'a> {
    op: Op,
    old: usize,
    new: usize,
    text: &'a str,
}

pub fn unified(path: &str, before: &str, after: &str) -> Option<String> {
    if before == after {
        return None;
    }
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    let lines = numbered(&a, &b, &script(&a, &b));
    let mut out = format!("--- {path}\n+++ {path}\n");
    for range in hunks(&lines) {
        write_hunk(&mut out, &lines[range]);
    }
    Some(out)
}

pub fn script<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut ops = vec![Op::Keep; prefix];
    ops.extend(myers(
        &a[prefix..a.len() - suffix],
        &b[prefix..b.len() - suffix],
    ));
    ops.extend(vec![Op::Keep; suffix]);
    ops
}

fn myers<T: PartialEq>(a: &[T], b: &[T]) -> Vec<Op> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = n + m;
    let offset = max + 1;
    let mut v = vec![0isize; (2 * max + 3) as usize];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for d in 0..=max {
        if d as usize > MAX_EDITS {
            break;
        }
        for k in (-d..=d).step_by(2) {
            let at = |k: isize| v[(offset + k) as usize];
            let down = k == -d || (k != d && at(k - 1) < at(k + 1));
            let mut x = if down { at(k + 1) } else { at(k - 1) + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(offset + k) as usize] = x;
            if x >= n && y >= m {
                trace.push(v[(offset - d) as usize..=(offset + d) as usize].to_vec());
                return backtrack(&trace, n, m);
            }
        }
        trace.push(v[(offset - d) as usize..=(offset + d) as usize].to_vec());
    }
    replaced(a.len(), b.len())
}

fn backtrack(trace: &[Vec<isize>], n: isize, m: isize) -> Vec<Op> {
    let (mut x, mut y) = (n, m);
    let mut ops = Vec::new();
    for d in (1..trace.len() as isize).rev() {
        let prev = &trace[(d - 1) as usize];
        let at = |k: isize| prev[(k + d - 1) as usize];
        let k = x - y;
        let down = k == -d || (k != d && at(k - 1) < at(k + 1));
        let prev_k = if down { k + 1 } else { k - 1 };
        let prev_x = at(prev_k);
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            ops.push(Op::Keep);
            x -= 1;
            y -= 1;
        }
        ops.push(if down { Op::Insert } else { Op::Delete });
        (x, y) = (prev_x, prev_y);
    }
    ops.extend(vec![Op::Keep; x as usize]);
    ops.reverse();
    ops
}

fn replaced(removed: usize, added: usize) -> Vec<Op> {
    let mut ops = vec![Op::Delete; removed];
    ops.extend(vec![Op::Insert; added]);
    ops
}

fn numbered<'a>(a: &[&'a str], b: &[&'a str], ops: &[Op]) -> Vec<Line<'a>> {
    let (mut old, mut new) = (0, 0);
    let mut lines = Vec::with_capacity(ops.len());
    for &op in ops {
        let text = if op == Op::Insert { b[new] } else { a[old] };
        lines.push(Line { op, old, new, text });
        old += usize::from(op != Op::Insert);
        new += usize::from(op != Op::Delete);
    }
    lines
}

fn hunks(lines: &[Line]) -> Vec<std::ops::Range<usize>> {
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for (index, _) in lines.iter().enumerate().filter(|(_, l)| l.op != Op::Keep) {
        let start = index.saturating_sub(CONTEXT);
        let end = (index + CONTEXT + 1).min(lines.len());
        match ranges.last_mut() {
            Some(last) if start <= last.end => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

fn write_hunk(out: &mut String, lines: &[Line]) {
    let old_count = lines.iter().filter(|l| l.op != Op::Insert).count();
    let new_count = lines.iter().filter(|l| l.op != Op::Delete).count();
    let old_start = lines[0].old + usize::from(old_count > 0);
    let new_start = lines[0].new + usize::from(new_count > 0);
    out.push_str(&format!(
        "@@ -{old_start},{old_count} +{new_start},{new_count} @@\n"
    ));
    for line in lines {
        let sign = match line.op {
            Op::Keep => ' ',
            Op::Delete => '-',
            Op::Insert => '+',
        };
        out.push(sign);
        out.push_str(line.text);
        out.push('\n');
    }
}

#[cfg(test)]
mod tests;
