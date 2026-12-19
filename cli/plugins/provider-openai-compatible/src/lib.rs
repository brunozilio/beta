pub mod compatible;
mod defaults;

use plugin::guest::Offer;
use std::sync::Arc;

pub fn offer() -> Offer {
    Offer {
        providers: vec![Arc::new(compatible::Compatible)],
        ..Offer::default()
    }
}
