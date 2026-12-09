use super::{Priced, flat, one, usd};
use sdk::price::Prices;

pub const XAI_PRICE_DATE: &str = "2026-11-30";
pub const XAI_SEARCH_PRICE: f64 = 0.005;

pub fn xai() -> Prices {
    let tiered = |i: f64, o: f64, r: f64, ti: f64, to: f64, tr: f64| {
        usd(i, o, r, flat(0.0)).over(199_999, ti, to, tr, flat(0.0))
    };
    Prices(vec![
        one("grok-4.7", tiered(2.0, 6.0, 0.5, 4.0, 12.0, 1.0)),
        one("grok-4.6", tiered(2.0, 6.0, 0.5, 4.0, 12.0, 1.0)),
        one("grok-4.5", tiered(2.0, 6.0, 0.3, 4.0, 12.0, 0.6)),
        one("grok-4.3", tiered(1.25, 2.5, 0.2, 2.5, 5.0, 0.4)),
        one(
            "grok-4.20-0309-reasoning",
            tiered(1.25, 2.5, 0.2, 2.5, 5.0, 0.4),
        ),
        one(
            "grok-4.20-0309-non-reasoning",
            tiered(1.25, 2.5, 0.2, 2.5, 5.0, 0.4),
        ),
        one(
            "grok-4.20-multi-agent-0309",
            tiered(1.25, 2.5, 0.2, 2.5, 5.0, 0.4),
        ),
    ])
}
