use super::limits::Limits;
use super::{Host, Session};
use crate::spend::Spend;
use crate::usage::Usage;
use sdk::Plan;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub struct Glance<'a> {
    host: &'a Host<'a>,
    limits: Result<Limits, String>,
    spend: Arc<Mutex<Spend>>,
    mode: Arc<AtomicUsize>,
    modes: Vec<&'static str>,
    pub model: String,
    pub effort: String,
    pub id: String,
    pub settings: String,
    pub used: u64,
    pub window: u64,
    pub usage: Usage,
}

impl<'a> Session<'a> {
    pub fn glance(&self) -> Glance<'a> {
        Glance {
            host: self.host,
            limits: self.limits(),
            spend: Arc::clone(&self.spend),
            mode: self.mode(),
            modes: self.modes().into_iter().map(|(name, _)| name).collect(),
            model: self.model().to_string(),
            effort: self.effort().to_string(),
            id: self.id.clone(),
            settings: self.settings_location(),
            used: self.used,
            window: self.window(),
            usage: self.usage(),
        }
    }
}

impl Glance<'_> {
    pub fn plan_limits(&self) -> Result<Plan, String> {
        match &self.limits {
            Ok(limits) => limits.read(self.host),
            Err(problem) => Err(problem.clone()),
        }
    }

    pub fn spend(&self) -> Spend {
        runtime::held(&self.spend).clone()
    }

    pub fn mode(&self) -> &str {
        let at = self.mode.load(Ordering::SeqCst) % self.modes.len().max(1);
        self.modes.get(at).copied().unwrap_or_default()
    }

    pub fn context_percent(&self) -> u64 {
        (self.used * 100 / self.window.max(1)).min(100)
    }
}
