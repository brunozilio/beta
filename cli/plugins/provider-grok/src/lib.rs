mod defaults;
pub mod grok;
pub mod prices;

use plugin::guest::Offer;
use std::sync::Arc;

pub fn offer() -> Offer {
    Offer {
        providers: vec![Arc::new(grok::Grok)],
        sign_ins: vec![(grok::ID, grok::sign_in)],
        tiers: grok::TIERS.to_vec(),
        ..Offer::default()
    }
}
