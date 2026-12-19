use crate::chatgpt::Chatgpt;
use crate::support::host::{Env, FakeHost};
use sdk::Provider;

pub fn env() -> Env {
    Env::new(Chatgpt.settings(), FakeHost::default())
}
