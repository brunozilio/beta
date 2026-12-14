use super::config::load;
use super::{Service, tools};
use sdk::Tool;
use signing::{Signer, Signing};
use std::sync::Arc;
use testkit::{Memory, Rig, Shelf, args};

pub const CONFIG: &str = r#"{"model":"m","connectors":[
    {"name":"jira","url":"https://jira.test/","token":"JIRA_TOKEN","about":"The tracker."},
    {"name":"cloud","url":"https://cloud.test","token":"JIRA_TOKEN","user":"JIRA_USER"},
    {"name":"figma","url":"https://figma.test","token":"FIGMA_TOKEN","header":"X-Figma-Token"},
    {"name":"open","url":"http://localhost:8080"},
    {"name":"zephyr","url":"https://zephyr.test","token":"ZEPHYR_TOKEN"},
    {"name":"atlas","kind":"mcp","url":"https://mcp.test/mcp","token":"JIRA_TOKEN","about":"Jira by MCP."}]}"#;

pub fn variable() -> Memory {
    let env = Memory::default();
    env.set_var("JIRA_TOKEN", "s3cret");
    env.set_var("JIRA_USER", "ana@corp.test");
    env.set_var("FIGMA_TOKEN", "fig");
    env
}

pub fn loaded(config: &str) -> Result<Vec<Service>, String> {
    let config = json::parse(config).map_err(|error| error.to_string())?;
    load(&config, &variable(), &Shelf::default())
}

pub fn offered_tools() -> Vec<Box<dyn Tool>> {
    tools(&super::Shared::new(loaded(CONFIG).unwrap()))
}

pub fn get(rig: &Rig, input: &str) -> Result<String, String> {
    offered_tools()[0].run(&rig.ctx(), &args(input))
}

pub const READY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}}"#;

pub fn mcp_rig(answer: &str) -> Rig {
    Rig::new().http_says(200, READY).http_says(200, answer)
}

pub const SIGNED: &str = r#"{"connectors":[
    {"name":"scanner","url":"https://api.scanner.test","scheme":"echo","user":"SCAN_ID","token":"SCAN_KEY"},
    {"name":"github","url":"https://api.github.test","token":"JIRA_TOKEN",
     "headers":{"Accept":"application/vnd.github+json","X-Second":"$JIRA_USER"}}]}"#;

pub struct Echo;

impl Signer for Echo {
    fn scheme(&self) -> &str {
        "echo"
    }

    fn sign(&self, signing: &Signing) -> Result<String, String> {
        match signing.secret {
            "bad" => Err("the key is not one this scheme takes".to_string()),
            secret => Ok(format!(
                "ECHO {} {} {}:{} {} {}",
                signing.method, signing.url, signing.user, secret, signing.now_ms, signing.nonce
            )),
        }
    }
}

pub fn more() -> Memory {
    let env = variable();
    env.set_var("SCAN_ID", "id7");
    env.set_var("SCAN_KEY", "k3y");
    env
}

pub fn signed_by(env: &Memory, signers: Vec<Arc<dyn Signer>>) -> Vec<Box<dyn Tool>> {
    let config = json::parse(SIGNED).unwrap();
    let services = load(&config, env, &Shelf::default()).unwrap();
    tools(&super::Shared::new(services).signed_by(signers))
}

pub fn signed_tools() -> Vec<Box<dyn Tool>> {
    signed_by(&more(), vec![Arc::new(Echo)])
}
