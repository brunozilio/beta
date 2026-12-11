use super::config::load;
use super::{Service, tools};
use sdk::Tool;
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
    {"name":"veracode","url":"https://api.veracode.com","scheme":"veracode","user":"VERA_ID","token":"VERA_KEY"},
    {"name":"github","url":"https://api.github.test","token":"JIRA_TOKEN",
     "headers":{"Accept":"application/vnd.github+json","X-Second":"$JIRA_USER"}}]}"#;

pub fn more() -> Memory {
    let env = variable();
    env.set_var("VERA_ID", "vera01ei-3ddaeeb10ca690df3fee5e3bd1c329fa");
    env.set_var(
        "VERA_KEY",
        &format!("vera01es-{}", "0123456789abcdef".repeat(8)),
    );
    env
}

pub fn signed_tools() -> Vec<Box<dyn Tool>> {
    let config = json::parse(SIGNED).unwrap();
    let services = load(&config, &more(), &Shelf::default()).unwrap();
    tools(&super::Shared::new(services))
}
