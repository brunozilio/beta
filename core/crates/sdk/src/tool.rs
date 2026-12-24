use crate::front::Front;
use crate::hook::Core;
use crate::ports::{Clock, Files, Http, Random, Shell, Vault};
use crate::turn::Image;
use json::Value;
use json::schema::Schema;

pub struct ToolCtx<'a> {
    pub root: &'a str,
    pub agent: &'a str,
    pub files: &'a dyn Files,
    pub shell: &'a dyn Shell,
    pub front: &'a dyn Front,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub vault: &'a dyn Vault,
    pub core: Option<&'a (dyn Core + Sync)>,
}

impl ToolCtx<'_> {
    pub fn real_root(&self) -> String {
        self.files.real(self.root)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Output {
    pub text: String,
    pub images: Vec<Image>,
}

impl From<String> for Output {
    fn from(text: String) -> Output {
        Output {
            text,
            images: Vec::new(),
        }
    }
}

pub trait Calls {
    fn tools(&self) -> Vec<&dyn Tool>;

    fn call(&self, calls: &[(String, Value)]) -> Vec<Result<Output, String>>;
}

pub trait Tool: Send + Sync {
    fn name(&self) -> &'static str;

    fn description(&self) -> &'static str;

    fn schema(&self) -> Schema;

    fn read_only(&self) -> bool;

    fn read_only_for(&self, _args: &Value) -> bool {
        self.read_only()
    }

    fn edits(&self) -> bool {
        !self.read_only()
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String>;

    fn run_output(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        self.run(ctx, args).map(Output::from)
    }

    fn run_calling(
        &self,
        ctx: &ToolCtx,
        args: &Value,
        _calls: &dyn Calls,
    ) -> Result<Output, String> {
        self.run_output(ctx, args)
    }

    fn run_whole(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        self.run_output(ctx, args)
    }

    fn calls_tools(&self) -> bool {
        false
    }

    fn one_at_a_time(&self) -> bool {
        false
    }

    fn main_only(&self) -> bool {
        false
    }

    fn skill(&self) -> Option<&'static str> {
        None
    }

    fn absorbs(&self, _name: &str) -> bool {
        false
    }

    fn paths(&self, _args: &Value) -> Vec<String> {
        Vec::new()
    }

    fn paths_in(&self, _ctx: &ToolCtx, args: &Value) -> Vec<String> {
        self.paths(args)
    }

    fn declared(&self, ctx: &ToolCtx, args: &Value) -> Vec<String> {
        let root = ctx.real_root();
        let real = |path: &String| match path.starts_with(['/', '~']) {
            true => ctx.files.real(path),
            false => ctx.files.real(&format!("{root}/{path}")),
        };
        self.paths_in(ctx, args).iter().map(real).collect()
    }

    fn preview(&self, _ctx: &ToolCtx, _args: &Value) -> Option<String> {
        None
    }
}

pub fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} is missing; pass it as a string"))
}

#[cfg(test)]
mod tests;
