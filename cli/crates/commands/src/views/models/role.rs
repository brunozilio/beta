use crate::app::App;
use builtin::agents::choices::{
    self, EXECUTE_EFFORT, EXECUTE_MODEL, SMALL_EFFORT, SMALL_MODEL, setting, small_effort,
};
use words::tr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Main,
    Small,
    Execute,
    Plugged(usize),
    Stage(&'static str),
}

const STAGES: [&str; 2] = ["plan_small", "build_small"];

pub(super) fn named(app: &App, name: &str) -> Option<Role> {
    let mut roles = app.plugins.models().into_iter();
    let found = roles.position(|role| role.name == name);
    found.map(Role::Plugged).or(match name {
        "small" => Some(Role::Small),
        "execute" => Some(Role::Execute),
        _ => STAGES
            .into_iter()
            .find(|stage| *stage == name)
            .map(Role::Stage),
    })
}

impl Role {
    fn other(self, app: &App) -> choices::Role {
        let named = |name: &str| choices::Role {
            name: name.to_string(),
            ..choices::Role::default()
        };
        match self {
            Role::Plugged(at) => app.plugins.models().get(at).cloned().unwrap_or_default(),
            Role::Stage(name) => named(name),
            Role::Main | Role::Small | Role::Execute => choices::Role::default(),
        }
    }

    pub(super) fn title(self, app: &App) -> String {
        match self {
            Role::Main => tr!("Main model").to_string(),
            Role::Small => tr!("Small model").to_string(),
            Role::Execute => tr!("Execute model").to_string(),
            _ => tr!("{} model", self.other(app).name),
        }
    }

    pub(super) fn effort_title(self, app: &App) -> String {
        match self {
            Role::Main => tr!("Main model effort").to_string(),
            Role::Small => tr!("Small model effort").to_string(),
            Role::Execute => tr!("Execute model effort").to_string(),
            _ => tr!("{} model effort", self.other(app).name),
        }
    }

    pub(super) fn model_key(self, app: &App) -> String {
        match self {
            Role::Main => "model".to_string(),
            Role::Small => SMALL_MODEL.to_string(),
            Role::Execute => EXECUTE_MODEL.to_string(),
            _ => self.other(app).key(),
        }
    }

    pub(super) fn effort_key(self, app: &App) -> String {
        match self {
            Role::Main => "effort".to_string(),
            Role::Small => SMALL_EFFORT.to_string(),
            Role::Execute => EXECUTE_EFFORT.to_string(),
            _ => self.other(app).effort_key(),
        }
    }

    pub(super) fn model<'a>(self, app: &'a App) -> &'a str {
        match self {
            Role::Main => app.session.model(),
            _ => setting(app.session.section(&self.model_key(app))),
        }
    }

    pub(super) fn effort<'a>(self, app: &'a App) -> &'a str {
        let kept = || app.session.section(&self.effort_key(app));
        match self {
            Role::Main => app.session.effort(),
            Role::Small => small_effort(kept()),
            _ => setting(kept()),
        }
    }

    pub(super) fn model_set(self, app: &App, model: &str) -> String {
        match self {
            Role::Main => tr!("Model set to {}", model),
            Role::Small => tr!("The small model is now {}", model),
            Role::Execute => tr!("The execute model is now {}", model),
            _ => tr!("The {} model is now {}", self.other(app).name, model),
        }
    }

    pub(super) fn effort_set(self, app: &App, level: &str) -> String {
        match self {
            Role::Main => tr!("Main model effort set to {}", level),
            Role::Small => tr!("Small model effort set to {}", level),
            Role::Execute => tr!("Execute model effort set to {}", level),
            _ => tr!("{} model effort set to {}", self.other(app).name, level),
        }
    }
}
