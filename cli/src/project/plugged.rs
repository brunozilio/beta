use super::Brought;
use json::Value;
use json::schema::Schema;
use sdk::hook::{Agents, Event, HookCtx, HookResult};
use sdk::{Calls, Hook, Output, Tool, ToolCtx};
use std::sync::Arc;

struct Lent(Arc<dyn Tool>);

impl Tool for Lent {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn description(&self) -> &'static str {
        self.0.description()
    }

    fn schema(&self) -> Schema {
        self.0.schema()
    }

    fn read_only(&self) -> bool {
        self.0.read_only()
    }

    fn read_only_for(&self, args: &Value) -> bool {
        self.0.read_only_for(args)
    }

    fn edits(&self) -> bool {
        self.0.edits()
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.0.run(ctx, args)
    }

    fn run_output(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        self.0.run_output(ctx, args)
    }

    fn run_calling(
        &self,
        ctx: &ToolCtx,
        args: &Value,
        calls: &dyn Calls,
    ) -> Result<Output, String> {
        self.0.run_calling(ctx, args, calls)
    }

    fn run_whole(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        self.0.run_whole(ctx, args)
    }

    fn calls_tools(&self) -> bool {
        self.0.calls_tools()
    }

    fn one_at_a_time(&self) -> bool {
        self.0.one_at_a_time()
    }

    fn main_only(&self) -> bool {
        self.0.main_only()
    }

    fn skill(&self) -> Option<&'static str> {
        self.0.skill()
    }

    fn absorbs(&self, name: &str) -> bool {
        self.0.absorbs(name)
    }

    fn paths(&self, args: &Value) -> Vec<String> {
        self.0.paths(args)
    }

    fn paths_in(&self, ctx: &ToolCtx, args: &Value) -> Vec<String> {
        self.0.paths_in(ctx, args)
    }

    fn declared(&self, ctx: &ToolCtx, args: &Value) -> Vec<String> {
        self.0.declared(ctx, args)
    }

    fn preview(&self, ctx: &ToolCtx, args: &Value) -> Option<String> {
        self.0.preview(ctx, args)
    }
}

struct Heard(Arc<dyn Hook>);

impl Hook for Heard {
    fn name(&self) -> &str {
        self.0.name()
    }

    fn event(&self) -> &str {
        self.0.event()
    }

    fn tools(&self) -> Option<Vec<&str>> {
        self.0.tools()
    }

    fn agents(&self) -> Agents {
        self.0.agents()
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        self.0.run(ctx, event)
    }
}

pub fn tools(brought: &Brought) -> Vec<Box<dyn Tool>> {
    let lent = |tool: &Arc<dyn Tool>| Box::new(Lent(Arc::clone(tool))) as Box<dyn Tool>;
    brought.tools.iter().map(lent).collect()
}

pub fn hooks(brought: &Brought) -> Vec<Box<dyn Hook>> {
    let heard = |hook: &Arc<dyn Hook>| Box::new(Heard(Arc::clone(hook))) as Box<dyn Hook>;
    brought.hooks.iter().map(heard).collect()
}

#[cfg(test)]
mod tests;
