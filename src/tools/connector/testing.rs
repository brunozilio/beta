use super::config::load;
use super::{Service, tools};
use crate::tools::testing::{Rig, args};
use sdk::Tool;
use std::cell::RefCell;
use std::rc::Rc;

pub const CONFIG: &str = r#"{"model":"m","connectors":[
    {"name":"jira","url":"https://jira.test/","token":"JIRA_TOKEN","about":"The tracker."},
    {"name":"cloud","url":"https://cloud.test","token":"JIRA_TOKEN","user":"JIRA_USER"},
    {"name":"figma","url":"https://figma.test","token":"FIGMA_TOKEN","header":"X-Figma-Token"},
    {"name":"open","url":"http://localhost:8080"},
    {"name":"zephyr","url":"https://zephyr.test","token":"ZEPHYR_TOKEN"},
    {"name":"atlas","kind":"mcp","url":"https://mcp.test/mcp","token":"JIRA_TOKEN","about":"Jira by MCP."}]}"#;

pub fn variable(name: &str) -> Option<String> {
    match name {
        "JIRA_TOKEN" => Some("s3cret".to_string()),
        "JIRA_USER" => Some("ana@corp.test".to_string()),
        "FIGMA_TOKEN" => Some("fig".to_string()),
        _ => None,
    }
}

pub fn loaded(config: &str) -> Result<Vec<Service>, String> {
    let rig = Rig::new().with_file("/home/config.json", config);
    load(&rig.files, "/home/config.json", &variable)
}

pub fn offered_tools() -> Vec<Box<dyn Tool>> {
    tools(&Rc::new(RefCell::new(loaded(CONFIG).unwrap())))
}

pub fn get(rig: &Rig, input: &str) -> Result<String, String> {
    offered_tools()[0].run(&rig.ctx(), &args(input))
}

pub const READY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;

pub fn mcp_rig(answer: &str) -> Rig {
    Rig::new()
        .http_says(200, READY)
        .http_says(202, "")
        .http_says(200, answer)
}

pub const SIGNED: &str = r#"{"connectors":[
    {"name":"veracode","url":"https://api.veracode.com","scheme":"veracode","user":"VERA_ID","token":"VERA_KEY"},
    {"name":"github","url":"https://api.github.test","token":"JIRA_TOKEN",
     "headers":{"Accept":"application/vnd.github+json","X-Second":"$JIRA_USER"}}]}"#;

pub fn more(name: &str) -> Option<String> {
    match name {
        "VERA_ID" => Some("vera01ei-3ddaeeb10ca690df3fee5e3bd1c329fa".to_string()),
        "VERA_KEY" => Some(format!("vera01es-{}", "0123456789abcdef".repeat(8))),
        other => variable(other),
    }
}

pub fn signed_tools() -> Vec<Box<dyn Tool>> {
    let rig = Rig::new().with_file("/home/config.json", SIGNED);
    let services = load(&rig.files, "/home/config.json", &more).unwrap();
    tools(&Rc::new(RefCell::new(services)))
}
