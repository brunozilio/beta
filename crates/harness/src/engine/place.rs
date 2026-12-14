use crate::session::Host;
use sdk::{Front, ToolCtx};

pub(crate) const MAIN: &str = "main";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub root: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub started_by: Vec<(String, String)>,
}

pub(crate) fn tool_ctx<'a>(host: &'a Host<'a>, front: &'a dyn Front) -> ToolCtx<'a> {
    placed(host, front, MAIN, &host.root)
}

pub(crate) fn placed<'a>(
    host: &'a Host<'a>,
    front: &'a dyn Front,
    agent: &'a str,
    root: &'a str,
) -> ToolCtx<'a> {
    ToolCtx {
        root,
        agent,
        files: host.lent.files,
        shell: host.lent.shell,
        front,
        http: host.http,
        clock: host.clock,
        random: host.random,
        vault: host.lent.vault,
        core: None,
    }
}
