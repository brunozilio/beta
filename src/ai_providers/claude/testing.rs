use super::Claude;
use crate::ai_providers::support::host::{Env, FakeHost};
use sdk::Provider;

pub fn env() -> Env {
    Env::new(Claude.settings(), FakeHost::default())
}
