use crate::chatgpt::Chatgpt;
use builtin::ai_providers::support::host::{Env, FakeHost};
use sdk::Provider;

pub fn env() -> Env {
    Env::new(Chatgpt.settings(), FakeHost::default())
}
