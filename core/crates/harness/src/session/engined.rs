use super::{Session, effort_of, split};
use crate::engine::{Account, Activity, Begun, Engine, Renewed};
use crate::trace::Trail;
use runtime::held;
use sdk::{Config, Refusal};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};

impl<'a> Session<'a> {
    pub(super) fn with_engine<T>(&mut self, work: impl FnOnce(&Engine) -> T) -> Result<T, Refusal> {
        let chosen = self.saved.model.clone();
        let (id, _) = split(&chosen)?;
        let mut config = self.connected(id)?;
        self.learn(id, &mut config);
        let (done, renewed) = self.engine_for(config, work)?;
        for each in renewed {
            if !self.models.iter().any(|model| model.provider == each.id) {
                self.models.extend(each.models);
            }
        }
        Ok(done)
    }

    pub(super) fn connected(&self, id: &str) -> Result<Config, Refusal> {
        let config = self.parts.found(id)?.credentials.get()?;
        let config = config.ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        Ok(config)
    }

    pub(super) fn engine_for<T>(
        &self,
        config: Config,
        work: impl FnOnce(&Engine) -> T,
    ) -> Result<(T, Vec<Renewed>), Refusal> {
        let chosen = &self.saved.model;
        let (id, model_id) = split(chosen)?;
        let instance = self.parts.found(id)?;
        let own = Arc::new(Account::new(instance, config, &self.models));
        let begun = Begun {
            at_ms: self.host.clock.now_ms(),
            from: held(&self.spend).count(),
            window: self.window(),
        };
        let engine = Engine {
            parts: &self.parts,
            begun,
            host: self.host,
            own,
            others: Mutex::new(Vec::new()),
            model_id,
            models: &self.models,
            effort: effort_of(&self.saved),
            configuration: self.saved.value(),
            conversation: &self.id,
            gate: &self.gate,
            threads: &self.threads,
            spend: &self.spend,
            seen: Mutex::new(self.messages.clone()),
            trail: Trail::new(self.message.clone()),
            kept: AtomicUsize::new(0),
            activity: Mutex::new(Activity::default()),
            metadata: &self.hooked.metadata,
            task: &self.hooked.task,
            woken: &self.hooked.woken,
            turn: self.hooked.turns,
        };
        let done = work(&engine);
        let mut used = vec![engine.own.renewed()];
        used.extend(held(&engine.others).iter().map(|each| each.renewed()));
        self.put_back(&used)?;
        Ok((done, used))
    }

    fn put_back(&self, used: &[Renewed]) -> Result<(), String> {
        let mut problem = None;
        for each in used {
            let Some(config) = &each.config else {
                continue;
            };
            let put = self.parts.found(each.id)?.credentials.put(config);
            problem = problem.or(put.err());
        }
        problem.map_or(Ok(()), Err)
    }
}
