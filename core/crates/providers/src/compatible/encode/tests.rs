use crate::compatible::Compatible;
use crate::jv::Jv;
use crate::support::host::{Env, FakeHost, encode, header, keyed, turn_of};
use json::Value;
use sdk::Provider;

#[test]
fn a_turn_streams_from_the_chat_completions_of_the_configured_address() {
    let mut env = Env::new(Compatible.settings(), FakeHost::default());
    env.settings = env.settings.with("api", "https://gateway.test/v1/");
    let turn = turn_of("qwen-3", "high");
    let request =
        encode(&Compatible, &env, &turn, None, &keyed(" sk-1 ")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(request.url, "https://gateway.test/v1/chat/completions");
    assert_eq!(
        header(&request.headers, "authorization"),
        Some("Bearer sk-1")
    );
    assert_eq!(
        header(&request.headers, "content-type"),
        Some("application/json")
    );
    assert_eq!(request.body.text("model"), "qwen-3");
    assert_eq!(request.body.at("stream"), &Value::Bool(true));
}
