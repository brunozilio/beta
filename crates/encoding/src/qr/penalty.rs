const FINDER: [bool; 7] = [true, false, true, true, true, false, true];

pub fn score(size: usize, dark: &[bool]) -> usize {
    let row = |y: usize| -> Vec<bool> { (0..size).map(|x| dark[y * size + x]).collect() };
    let column = |x: usize| -> Vec<bool> { (0..size).map(|y| dark[y * size + x]).collect() };
    let lines: Vec<Vec<bool>> = (0..size).map(row).chain((0..size).map(column)).collect();
    let runs: usize = lines.iter().map(|line| runs(line) + finders(line)).sum();
    runs + blocks(size, dark) + balance(dark)
}

fn runs(line: &[bool]) -> usize {
    let mut total = 0;
    let mut length = 1;
    for at in 1..=line.len() {
        if at < line.len() && line[at] == line[at - 1] {
            length += 1;
            continue;
        }
        if length >= 5 {
            total += length - 2;
        }
        length = 1;
    }
    total
}

fn finders(line: &[bool]) -> usize {
    let light = |from: usize, to: usize| (from..to).all(|at| line.get(at).is_none_or(|dark| !dark));
    let found = (0..line.len().saturating_sub(6)).filter(|&at| {
        line[at..at + 7] == FINDER && (light(at.saturating_sub(4), at) || light(at + 7, at + 11))
    });
    found.count() * 40
}

fn blocks(size: usize, dark: &[bool]) -> usize {
    let mut total = 0;
    for y in 0..size - 1 {
        for x in 0..size - 1 {
            let at = y * size + x;
            let color = dark[at];
            if dark[at + 1] == color && dark[at + size] == color && dark[at + size + 1] == color {
                total += 3;
            }
        }
    }
    total
}

fn balance(dark: &[bool]) -> usize {
    let total = dark.len().max(1);
    let count = dark.iter().filter(|dark| **dark).count();
    let k = (count * 20)
        .abs_diff(total * 10)
        .div_ceil(total)
        .saturating_sub(1);
    k * 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_runs_and_lopsided_codes_cost_more() {
        assert_eq!(runs(&[true; 5]), 3);
        assert_eq!(runs(&[true, false, true, false]), 0);
        assert_eq!(balance(&[true, false]), 0);
        assert!(balance(&[true; 10]) > 0);
    }
}
