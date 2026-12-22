use crate::prices::{Priced, one, timed, usd};
use sdk::price::{CacheWrite, Prices};

fn written(input: f64) -> CacheWrite {
    timed(input * 1.25, input * 2.0)
}

pub fn anthropic() -> Prices {
    let rows = [
        ("claude-fable-5-2", 8.0, 40.0, 0.2),
        ("claude-mythos-5-2", 8.0, 40.0, 0.2),
        ("claude-fable-5-1", 10.0, 50.0, 0.25),
        ("claude-mythos-5-1", 10.0, 50.0, 0.25),
        ("claude-fable-5", 10.0, 50.0, 1.0),
        ("claude-mythos-5", 10.0, 50.0, 1.0),
        ("claude-opus-5-6", 4.0, 20.0, 0.2),
        ("claude-opus-5-5", 4.0, 20.0, 0.2),
        ("claude-opus-5", 5.0, 25.0, 0.5),
        ("claude-opus-4-8", 5.0, 25.0, 0.5),
        ("claude-opus-4-7", 5.0, 25.0, 0.5),
        ("claude-opus-4-6", 5.0, 25.0, 0.5),
        ("claude-opus-4-5", 5.0, 25.0, 0.5),
        ("claude-opus-4-1", 15.0, 75.0, 1.5),
        ("claude-sonnet-5-6", 2.0, 10.0, 0.1),
        ("claude-sonnet-5-5", 2.0, 10.0, 0.1),
        ("claude-sonnet-5", 2.0, 10.0, 0.2),
        ("claude-sonnet-4-6", 3.0, 15.0, 0.3),
        ("claude-sonnet-4-5", 3.0, 15.0, 0.3),
    ];
    let mut table: Vec<_> = rows
        .iter()
        .map(|(model, input, output, read)| {
            one(model, usd(*input, *output, *read, written(*input)))
        })
        .collect();
    let haiku = usd(0.1, 0.5, 0.01, written(0.1)).over(100_000, 0.5, 2.5, 0.05, written(0.5));
    table.push(one("claude-haiku-5-5", haiku));
    table.push(one("claude-haiku-4-5", usd(1.0, 5.0, 0.1, written(1.0))));
    Prices(table)
}

#[cfg(test)]
mod tests;
