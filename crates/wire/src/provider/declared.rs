use crate::codec::{Fields, Wire, get};
use json::Value;
use sdk::{Info, Pricing, Provider, Setting};

#[derive(Debug, Clone, PartialEq)]
pub struct Declared {
    pub info: Info,
    pub settings: Vec<Setting>,
    pub pricing: Pricing,
    pub session: bool,
    pub plan_limits: bool,
    pub web_search: bool,
}

impl Declared {
    pub fn of(provider: &dyn Provider) -> Declared {
        Declared {
            info: provider.info(),
            settings: provider.settings().to_vec(),
            pricing: provider.pricing(),
            session: provider.session().is_some(),
            plan_limits: provider.plan_limits().is_some(),
            web_search: provider.web_search().is_some(),
        }
    }
}

impl Wire for Declared {
    fn put(&self) -> Value {
        Fields::new()
            .with("info", &self.info)
            .with("settings", &self.settings)
            .with("pricing", &self.pricing)
            .with("session", &self.session)
            .with("plan_limits", &self.plan_limits)
            .with("web_search", &self.web_search)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Declared {
            info: get(value, "info")?,
            settings: get(value, "settings")?,
            pricing: get(value, "pricing")?,
            session: get(value, "session")?,
            plan_limits: get(value, "plan_limits")?,
            web_search: get(value, "web_search")?,
        })
    }
}
