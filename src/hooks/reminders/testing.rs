use sdk::{Past, ToolCtx};
use testkit::{Bench, Memory, Screen};

#[derive(Default)]
pub struct Bed {
    pub disk: Memory,
    pub screen: Screen,
    pub bench: Bench,
}

impl Bed {
    pub fn ctx(&self) -> ToolCtx<'_> {
        ToolCtx {
            root: "/work",
            files: &self.disk,
            shell: &self.disk,
            front: &self.screen,
            http: &self.bench,
            clock: &self.bench,
            random: &self.bench,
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
