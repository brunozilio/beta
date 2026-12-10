use super::Claude;
use crate::support::host::{Env, FakeHost};
use sdk::Provider;

pub fn env() -> Env {
    Env::new(Claude.settings(), FakeHost::default())
}
