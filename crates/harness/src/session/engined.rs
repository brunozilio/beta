use super::{Session, effort_of, small_effort_of, split};
use crate::engine::{Activity, Begun, Engine};
use crate::trace::Trail;
use runtime::{held, inner};
use sdk::{Config, Refusal};
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

pub(super) type Renewed = Mutex<Option<(String, Config)>>;

impl<'a> Session<'a> {
    pub(super) fn with_engine<T>(&mut self, work: impl FnOnce(&Engine) -> T) -> Result<T, Refusal> {
        if let Some((id, renewed)) = held(&self.hooked.renewed).take() {
            self.saved.keep(&id, renewed);
            self.save()?;
        }
        let chosen = self.saved.model.clone();
        let (id, _) = split(&chosen)?;
        let mut config = self.connected(id)?;
        self.learn(id, &mut config);
        let (done, renewed) = self.engine_for(config, work)?;
        if let Some(renewed) = renewed {
            self.saved.keep(id, renewed);
            self.save()?;
        }
        Ok(done)
    }

    pub(super) fn connected(&self, id: &str) -> Result<Config, Refusal> {
        let config = self.saved.config(id).cloned();
        let config = config.ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        Ok(config)
    }

    pub(super) fn engine_for<T>(
        &self,
        config: Config,
        work: impl FnOnce(&Engine) -> T,
    ) -> Result<(T, Option<Config>), Refusal> {
        let chosen = &self.saved.model;
        let (id, model_id) = split(chosen)?;
        let provider = self.parts.provider(id)?;
        let begun = Begun {
            at_ms: self.host.clock.now_ms(),
            from: held(&self.spend).count(),
            window: self.window(),
        };
        let engine = Engine {
            parts: &self.parts,
            begun,
            host: self.host,
            provider,
            settings: self.saved.settings(id, provider.settings()),
            model: self.models.iter().find(|model| model.id == *chosen),
            model_id,
            models: &self.models,
            small: &self.saved.small_model,
            execute: &self.saved.execute_model,
            review: &self.saved.review_model,
            effort: effort_of(&self.saved),
            small_effort: small_effort_of(&self.saved),
            style: self.parts.style(&self.saved.style),
            conversation: &self.id,
            hooks: &self.saved.hooks,
            gate: &self.gate,
            config: Mutex::new(config.clone()),
            threads: &self.threads,
            spend: &self.spend,
            seen: Mutex::new(Vec::new()),
            trail: Trail::new(self.message.clone()),
            kept: AtomicUsize::new(0),
            activity: Mutex::new(Activity::default()),
            metadata: &self.hooked.metadata,
            woken: &self.hooked.woken,
            turn: self.hooked.turns,
        };
        let done = work(&engine);
        let renewed = inner(engine.config);
        Ok((done, (renewed != config).then_some(renewed)))
    }
}
