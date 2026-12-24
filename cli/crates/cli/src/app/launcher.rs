use std::env;

pub fn inherited() -> Vec<(String, String)> {
    let within = remote::process::within();
    env::vars().filter(|(name, _)| *name != within).collect()
}
