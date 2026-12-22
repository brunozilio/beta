use crate::prices::{Priced, always, dated, flat, one, openai::sol_promotion, usd};
use sdk::price::{Price, Prices};

fn grok() -> Price {
    usd(2.0, 6.0, 0.5, flat(0.0)).over(200_000, 4.0, 12.0, 1.0, flat(0.0))
}

pub fn others() -> Prices {
    let luna = usd(0.2, 1.2, 0.02, flat(0.25)).over(200_000, 0.4, 1.8, 0.04, flat(0.5));
    Prices(vec![
        dated("gpt-5.6-sol", vec![always(sol_promotion())]),
        one("gpt-5.6-luna", luna),
        one("grok-4.7", grok()),
        one("grok-4.5", grok()),
    ])
}
