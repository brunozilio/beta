use crate::ai_providers::chatgpt::Chatgpt;
use crate::ai_providers::support::host::{Env, FakeHost};
use sdk::Provider;

pub fn env() -> Env {
    Env::new(Chatgpt.settings(), FakeHost::default())
}
