use super::limits::Limits;
use super::{Host, Session};
use crate::usage::Usage;
use sdk::Plan;
use sdk::spend::Spend;
use std::sync::{Arc, Mutex};

pub struct Glance<'a> {
    host: &'a Host<'a>,
    limits: Result<Limits, String>,
    spend: Arc<Mutex<Spend>>,
    pub model: String,
    pub effort: String,
    pub id: String,
    pub used: u64,
    pub window: u64,
    pub compact_at: Option<u64>,
    pub usage: Usage,
}

impl<'a> Session<'a> {
    pub fn glance(&self) -> Glance<'a> {
        Glance {
            host: self.host,
            limits: self.limits(),
            spend: Arc::clone(&self.spend),
            model: self.model().to_string(),
            effort: self.effort().to_string(),
            id: self.id.clone(),
            used: self.used,
            window: self.window(),
            compact_at: self.compact_at(),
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

    pub fn home(&self) -> &str {
        &self.host.home
    }

    pub fn spend(&self) -> Spend {
        runtime::held(&self.spend).clone()
    }

    pub fn context_percent(&self) -> u64 {
        (self.used * 100 / self.window.max(1)).min(100)
    }
}
