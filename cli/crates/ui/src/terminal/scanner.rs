use crate::theme::Theme;
use std::time::Duration;

const CELLS: usize = 8;

const TRAIL: usize = 3;

const STEP_MS: u128 = 120;

const LIT: &str = "■";

const EMPTY: &str = "·";

pub(super) fn scanner(theme: &Theme, elapsed: Duration, motion: bool) -> String {
    let step = if motion {
        (elapsed.as_millis() / STEP_MS) as usize
    } else {
        TRAIL
    };
    strengths(step)
        .iter()
        .map(|strength| match strength {
            Some(strength) => theme.glow(*strength, LIT),
            None => theme.dim(EMPTY),
        })
        .collect()
}

fn strengths(step: usize) -> [Option<usize>; CELLS] {
    let mut cells = [None; CELLS];
    for back in (0..=TRAIL).rev() {
        let Some(earlier) = step.checked_sub(back) else {
            continue;
        };
        cells[position(earlier)] = Some(TRAIL - back);
    }
    cells
}

fn position(step: usize) -> usize {
    let span = CELLS - 1;
    let at = step % (2 * span);
    if at <= span { at } else { 2 * span - at }
}

#[cfg(test)]
mod tests;
