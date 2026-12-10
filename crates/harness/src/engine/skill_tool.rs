use crate::session::Parts;
use json::Value;
use json::schema::{Schema, required};
use sdk::tool::text;
use sdk::{Tool, ToolCtx};

pub struct SkillTool<'a> {
    pub parts: &'a Parts,
}

impl Tool for SkillTool<'_> {
    fn name(&self) -> &'static str {
        "skill"
    }

    fn description(&self) -> &'static str {
        "Loads the instructions of a skill listed in the instructions. Follow them for the task at hand."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "name",
            Schema::String,
            "The name of the skill",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let name = text(args, "name")?;
        let skills = &self.parts.skills;
        let found = skills.iter().find(|skill| skill.name() == name);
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
