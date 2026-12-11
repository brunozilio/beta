use super::{Engine, Part, ctx, kit, tool_ctx};
use runtime::{Job, Link};
use sdk::{Agent, Front, Refusal};

impl Engine<'_> {
    pub(super) fn with_job<T>(
        &self,
        agent: &dyn Agent,
        front: &dyn Front,
        part: Part,
        work: impl FnOnce(&Job) -> T,
    ) -> Result<T, Refusal> {
        let main = part == Part::Main;
        let host = self.host;
        let ctx = ctx(host, &self.settings);
        let tool_ctx = tool_ctx(host, front);
        let kit = kit::Kit::new(self);
        let mut tools = self.parts.offered(agent);
        kit.add(&mut tools, part, self);
        let helpers: &[Box<dyn Agent>] = if main { self.parts.helpers() } else { &[] };
        let context = self.context(&tool_ctx, main);
        let editing = if main {
            self.editing_prompt()
        } else {
            String::new()
        };
        let prompt = crate::prompt::Prompt {
            root: &host.root,
            context: &context,
            helpers,
            skills: &self.parts.skills,
            delegated: !main,
            style: self
                .style
                .filter(|_| main)
                .map_or("", |style| style.instructions()),
            language: if main { self.language } else { "" },
            background: main && self.background,
            editing: &editing,
            texts: &self.parts.prompts,
        };
        let system = crate::prompt::system(agent, &prompt);
        let conversation = part.key(self.conversation, agent.name());
        let (model, model_id) = self.model_for(agent.tier());
        let job = Job {
            link: Link {
                provider: self.provider,
                ctx: &ctx,
                model,
            },
            model: model_id,
            system: &system,
            effort: self.effort_for(agent.tier(), agent.effort()),
            max_tokens: self.output_limit(model)?,
            conversation: &conversation,
            cache: part.cache(),
            tools: &tools,
            ctx: &tool_ctx,
        };
        Ok(work(&job))
    }
}
