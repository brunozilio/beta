pub mod antigravity;
pub mod chatgpt;
pub mod claude;
pub mod compatible;
pub mod copilot;
pub mod grok;
pub mod jv;
pub mod kiro;
pub mod local;
pub mod prices;
pub mod support;
pub mod wires;

use sdk::{Config, Ctx, Provider};
use std::sync::Arc;

pub type SignIn = fn(&Ctx) -> Result<Config, String>;

pub struct Built {
    pub provider: Arc<dyn Provider>,
    pub sign_in: Option<SignIn>,
    pub tiers: Vec<[&'static str; 3]>,
}

fn built(
    provider: impl Provider + 'static,
    sign_in: Option<SignIn>,
    tiers: &[[&'static str; 3]],
) -> Built {
    Built {
        provider: Arc::new(provider),
        sign_in,
        tiers: tiers.to_vec(),
    }
}

pub fn all() -> Vec<Built> {
    vec![
        built(claude::Claude, Some(claude::sign_in), &claude::TIERS),
        built(chatgpt::Chatgpt, Some(chatgpt::sign_in), &chatgpt::TIERS),
        built(
            antigravity::Antigravity,
            Some(antigravity::sign_in),
            &antigravity::TIERS,
        ),
        built(copilot::Copilot, Some(copilot::sign_in), &copilot::TIERS),
        built(grok::Grok, Some(grok::sign_in), &grok::TIERS),
        built(kiro::Kiro, Some(kiro::sign_in), &kiro::TIERS),
        built(compatible::Compatible, None, &[]),
        built(local::Local, Some(local::sign_in), &local::TIERS),
    ]
}

#[cfg(test)]
mod tests;
