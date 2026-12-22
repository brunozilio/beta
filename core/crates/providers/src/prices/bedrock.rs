use super::{Priced, flat, one, usd};
use sdk::price::Prices;

pub fn bedrock() -> Prices {
    let rows = [
        ("claude-fable-5.2", 8.0, 40.0, 0.2, 10.0),
        ("claude-fable-5.1", 10.0, 50.0, 0.25, 12.5),
        ("claude-opus-5.6", 4.0, 20.0, 0.2, 5.0),
        ("claude-opus-5.5", 4.0, 20.0, 0.2, 5.0),
        ("claude-opus-5", 5.0, 25.0, 0.5, 6.25),
        ("claude-opus-4.8", 5.0, 25.0, 0.5, 6.25),
        ("claude-opus-4.7", 5.0, 25.0, 0.5, 6.25),
        ("claude-opus-4.6", 5.0, 25.0, 0.5, 6.25),
        ("claude-opus-4.5", 5.0, 25.0, 0.5, 6.25),
        ("claude-sonnet-5.6", 2.0, 10.0, 0.1, 2.5),
        ("claude-sonnet-5.5", 2.0, 10.0, 0.1, 2.5),
        ("claude-sonnet-5", 2.0, 10.0, 0.2, 2.5),
        ("claude-sonnet-4.6", 3.0, 15.0, 0.3, 3.75),
        ("claude-sonnet-4.5", 3.0, 15.0, 0.3, 3.75),
    ];
    let mut table: Vec<_> = rows
        .iter()
        .map(|(model, i, o, r, w)| one(model, usd(*i, *o, *r, flat(*w))))
        .collect();
    let haiku = usd(0.1, 0.5, 0.01, flat(0.125)).over(100_000, 0.5, 2.5, 0.05, flat(0.625));
    table.push(one("claude-haiku-5.5", haiku));
    table.push(one("claude-haiku-4.5", usd(1.0, 5.0, 0.1, flat(1.25))));
    Prices(table)
}
