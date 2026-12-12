use sdk::{Past, ToolCtx};
use testkit::{Bench, Memory, Screen, Shelf};

#[derive(Default)]
pub struct Bed {
    pub disk: Memory,
    pub screen: Screen,
    pub bench: Bench,
    pub shelf: Shelf,
}

impl Bed {
    pub fn ctx(&self) -> ToolCtx<'_> {
        ToolCtx {
            root: "/work",
            agent: "main",
            files: &self.disk,
            shell: &self.disk,
            front: &self.screen,
            http: &self.bench,
            clock: &self.bench,
            random: &self.bench,
            vault: &self.shelf,
        }
    }
}

pub fn past(tool: &str, args: &str, ok: bool) -> Past {
    Past {
        tool: tool.to_string(),
        args: args.to_string(),
        ok,
    }
}
