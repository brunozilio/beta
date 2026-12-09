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
mod tests {
    use super::{Op, script, unified};

    #[test]
    fn script_works_on_any_sequence() {
        let ops = script(&['a', 'b', 'c'], &['a', 'x', 'c']);
        assert_eq!(ops, vec![Op::Keep, Op::Delete, Op::Insert, Op::Keep]);
    }

    #[test]
    fn same_text_has_no_diff() {
        assert_eq!(unified("f", "a\n", "a\n"), None);
    }

    #[test]
    fn one_changed_line_keeps_three_lines_of_context() {
        let before = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let after = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n";
        assert_eq!(
            unified("f", before, after).unwrap(),
            "--- f\n+++ f\n@@ -2,7 +2,7 @@\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n"
        );
    }

    #[test]
    fn a_new_file_is_all_additions() {
        assert_eq!(
            unified("f", "", "a\nb\n").unwrap(),
            "--- f\n+++ f\n@@ -0,0 +1,2 @@\n+a\n+b\n"
        );
    }

    #[test]
    fn far_apart_changes_get_their_own_hunks() {
        let before: String = (1..=20).map(|n| format!("{n}\n")).collect();
        let after: String = (1..=20)
            .filter(|n| *n != 19)
            .map(|n| {
                if n == 2 {
                    "two\n".to_string()
                } else {
                    format!("{n}\n")
                }
            })
            .collect();
        let diff = unified("f", &before, &after).unwrap();
        assert_eq!(diff.matches("@@ -").count(), 2);
        assert!(diff.contains("-2\n+two\n"));
        assert!(diff.contains("@@ -16,5 +16,4 @@\n 16\n 17\n 18\n-19\n 20\n"));
    }

    #[test]
    fn interleaved_changes_keep_the_shared_lines() {
        let diff = unified("f", "a\nb\nc\nd\n", "a\nx\nc\ny\n").unwrap();
        assert_eq!(
            diff,
            "--- f\n+++ f\n@@ -1,4 +1,4 @@\n a\n-b\n+x\n c\n-d\n+y\n"
        );
    }
}
