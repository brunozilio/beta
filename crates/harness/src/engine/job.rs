use super::{Engine, MAIN, Part, Place, Seat, ctx, kit, placed};
use runtime::{Job, Link, Shape};
use sdk::hook::{Event, Update};
use sdk::{Agent, Front, Refusal};

impl Engine<'_> {
    pub(super) fn with_job<T>(
        &self,
        agent: &dyn Agent,
        front: &dyn Front,
        (part, who): (Part, &str),
        place: &Place,
        work: impl FnOnce(&Job) -> T,
    ) -> Result<T, Refusal> {
        let main = part == Part::Main;
        let host = self.host;
        let root = place.root.as_deref().unwrap_or(&host.root);
        let caller = if main { MAIN } else { who };
        let tool_ctx = placed(host, front, caller, root);
        let helpers = if main {
            self.parts.helpers()
        } else {
            Vec::new()
        };
        let skills = self.parts.skills_for(agent);
        let context = self.context(&tool_ctx, main);
        let prompt = crate::prompt::Prompt {
            root,
            context: &context,
            helpers: &helpers,
            skills: &skills,
            delegated: !main,
            style: self
                .style
                .filter(|_| main)
                .map_or("", |style| style.instructions()),
            language: if main { self.language } else { "" },
            background: main && self.background,
            texts: &self.parts.prompts,
        };
        let mut system = crate::prompt::system(agent, &prompt);
        let seat = Seat {
            thread: caller,
            main,
            front,
            started: &place.started_by,
            messages: &[],
            root,
        };
        let built = Event::SystemPrompt { system: &system };
        if let Some(Update::System(updated)) = self.fire(&seat, &built).update {
            system = updated;
        }
        if let Some(note) = self.parts.veil.as_deref().and_then(|veil| veil.note()) {
            system = format!("{system}\n\n{note}");
        }
        self.with_system(agent, front, (part, who), place, &system, work)
    }

    pub(super) fn with_system<T>(
        &self,
        agent: &dyn Agent,
        front: &dyn Front,
        (part, who): (Part, &str),
        place: &Place,
        system: &str,
        work: impl FnOnce(&Job) -> T,
    ) -> Result<T, Refusal> {
        let main = part == Part::Main;
        let host = self.host;
        let ctx = ctx(host, &self.settings);
        let root = place.root.as_deref().unwrap_or(&host.root);
        let caller = if main { MAIN } else { who };
        let tool_ctx = placed(host, front, caller, root);
        let kit = kit::Kit::new(self, agent);
        let mut tools = self.parts.offered(agent);
        kit.add(&mut tools, part, self);
        let conversation = part.key(self.conversation, agent.name());
        let (model, model_id) = self.model_of(agent, place)?;
        let seat = Seat {
            thread: caller,
            main,
            front,
            started: &place.started_by,
            messages: &[],
            root,
        };
        let shaping = self.shaping(seat);
        let job = Job {
            link: Link {
                provider: self.provider,
                ctx: &ctx,
                model,
                veil: self.parts.veil.as_deref(),
                shape: shaping.as_ref().map(|shaping| shaping as &dyn Shape),
            },
            model: model_id,
            system,
            effort: self.effort_of(agent, place),
            max_tokens: self.output_limit(model)?,
            conversation: &conversation,
            cache: part.cache(),
            tools: &tools,
            ctx: &tool_ctx,
        };
        Ok(work(&job))
    }
}
