use crate::gate::Gate;
use crate::session::Parts;
use json::Value;
use json::schema::{Schema, optional, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Tool, ToolCtx};
use std::sync::Mutex;

pub struct SkillTool<'a> {
    pub parts: &'a Parts,
    pub gate: &'a Mutex<Gate>,
}

impl Tool for SkillTool<'_> {
    fn name(&self) -> &'static str {
        "Skill"
    }

    fn description(&self) -> &'static str {
        "Loads the instructions of a skill listed in the instructions. Follow them for the task at hand."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("skill", Schema::String, "The name of the skill"),
            optional("args", Schema::String, "Optional arguments for the skill"),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let name = text(args, "skill")?;
        let skills = &self.parts.skills;
        let found = skills.iter().find(|skill| skill.name() == name);
        if found.is_some() {
            held(self.gate).load(name);
            let given = args.get("args").and_then(Value::as_str).unwrap_or_default();
            ctx.front.show(&sdk::Show::Stage {
                skill: name,
                args: given,
            });
        }
        found
            .map(|skill| skill.instructions().to_string())
            .ok_or_else(|| {
                let known: Vec<&str> = skills.iter().map(|skill| skill.name()).collect();
                format!(
                    "there is no skill named {name}; use one of: {}",
                    known.join(", ")
                )
            })
    }
}
