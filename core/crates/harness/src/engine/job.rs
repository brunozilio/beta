use super::{Account, Engine, MAIN, Part, Place, Seat, ctx, kit, lent, placed};
use runtime::{Job, Link, Shape};
use sdk::hook::{Event, Update};
use sdk::{Agent, Front, Refusal, ToolCtx};

impl Engine<'_> {
    pub(super) fn with_job<T>(
        &self,
        agent: &dyn Agent,
        front: &dyn Front,
        (part, who): (Part, &str),
        place: &Place,
        work: impl FnOnce(&Job, &Account) -> T,
    ) -> Result<T, Refusal> {
        let main = part == Part::Main;
        let host = self.host;
        let root = place.root.as_deref().unwrap_or(&host.root);
        let caller = if main { MAIN } else { who };
        let _sitting = self.sit(caller, agent.name());
        let helpers = match main {
            true => self.parts.helpers(),
            false => Vec::new(),
        };
        let agents: Vec<(&str, &str)> = helpers
            .iter()
            .map(|each| (each.name(), each.description()))
            .collect();
        let skills = self.parts.skills_for(agent);
        let skills: Vec<(&str, &str)> = skills
            .iter()
            .map(|each| (each.name(), each.description()))
            .collect();
        let mut system = agent.instructions().to_string();
        let seat = Seat {
            thread: caller,
            main,
            front,
            started: &place.started_by,
            messages: &[],
            root,
        };
        let built = Event::SystemPrompt {
            system: &system,
            agents: &agents,
            skills: &skills,
        };
        if let Some(Update::System(updated)) = self.fire(&seat, &built).update {
            system = updated;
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
        work: impl FnOnce(&Job, &Account) -> T,
    ) -> Result<T, Refusal> {
        let main = part == Part::Main;
        let host = self.host;
        let named = self.model_of(agent, place)?;
        let account = named.account.as_ref();
        let model = named.model.as_ref();
        let ctx = ctx(host, &account.settings);
        let root = place.root.as_deref().unwrap_or(&host.root);
        let caller = if main { MAIN } else { who };
        let lent = lent::Lent {
            engine: self,
            thread: caller,
            main,
            front,
            root,
            started: &place.started_by,
        };
        let tool_ctx = ToolCtx {
            core: Some(&lent),
            ..placed(host, front, caller, root)
        };
        let kit = kit::Kit::new(self, agent, &place.started_by);
        let mut tools = self.parts.offered(agent);
        kit.add(&mut tools, part, self);
        let conversation = part.key(self.conversation, agent.name());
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
                provider: account.provider(),
                credentials: self.parts.found(account.id())?.credentials.as_ref(),
                ctx: &ctx,
                model,
                shape: shaping.as_ref().map(|shaping| shaping as &dyn Shape),
            },
            model: &named.id,
            system,
            effort: named.effort.as_deref().unwrap_or(self.effort),
            max_tokens: Self::output_limit(account, model)?,
            conversation: &conversation,
            cache: part.cache(),
            tools: &tools,
            ctx: &tool_ctx,
        };
        Ok(work(&job, account))
    }
}
