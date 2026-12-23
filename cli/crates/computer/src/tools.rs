use crate::spec;
use json::Value;
use json::schema::Schema;
use sdk::{Front, Output, Tool, ToolCtx};
use std::sync::Arc;

pub trait Hands: Send + Sync {
    fn call(&self, name: &str, input: &Value, front: &dyn Front) -> Result<Output, String>;
}

struct ComputerTool {
    declared: &'static Value,
    hands: Arc<dyn Hands>,
}

fn field(declared: &'static Value, name: &str) -> &'static str {
    declared
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub fn tools(hands: &Arc<dyn Hands>) -> Vec<Box<dyn Tool>> {
    let made = spec::declared().iter().map(|declared| {
        Box::new(ComputerTool {
            declared,
            hands: Arc::clone(hands),
        }) as Box<dyn Tool>
    });
    made.collect()
}

impl Tool for ComputerTool {
    fn name(&self) -> &'static str {
        field(self.declared, "name")
    }

    fn description(&self) -> &'static str {
        field(self.declared, "description")
    }

    fn schema(&self) -> Schema {
        let declared = self.declared.get("inputSchema").cloned();
        Schema::Declared(Box::new(declared.unwrap_or(Value::Null)))
    }

    fn read_only(&self) -> bool {
        spec::read_only(self.name(), &Value::Null)
    }

    fn read_only_for(&self, args: &Value) -> bool {
        spec::read_only(self.name(), args)
    }

    fn edits(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.run_output(ctx, args).map(|output| output.text)
    }

    fn run_output(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        self.hands.call(self.name(), args, ctx.front)
    }

    fn main_only(&self) -> bool {
        true
    }
}
