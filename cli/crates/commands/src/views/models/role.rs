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
}

fn plugged(app: &App, at: usize) -> choices::Role {
    app.plugins.models().get(at).cloned().unwrap_or_default()
}

pub(super) fn named(app: &App, name: &str) -> Option<Role> {
    let mut roles = app.plugins.models().into_iter();
    let found = roles.position(|role| role.name == name);
    found.map(Role::Plugged).or(match name {
        "small" => Some(Role::Small),
        "execute" => Some(Role::Execute),
        _ => None,
    })
}

impl Role {
    pub(super) fn title(self, app: &App) -> String {
        match self {
            Role::Main => tr!("Main model").to_string(),
            Role::Small => tr!("Small model").to_string(),
            Role::Execute => tr!("Execute model").to_string(),
            Role::Plugged(at) => tr!("{} model", plugged(app, at).name),
        }
    }

    pub(super) fn effort_title(self, app: &App) -> String {
        match self {
            Role::Main => tr!("Main model effort").to_string(),
            Role::Small => tr!("Small model effort").to_string(),
            Role::Execute => tr!("Execute model effort").to_string(),
            Role::Plugged(at) => tr!("{} model effort", plugged(app, at).name),
        }
    }

    pub(super) fn model_key(self, app: &App) -> String {
        match self {
            Role::Main => "model".to_string(),
            Role::Small => SMALL_MODEL.to_string(),
            Role::Execute => EXECUTE_MODEL.to_string(),
            Role::Plugged(at) => plugged(app, at).key(),
        }
    }

    pub(super) fn effort_key(self, app: &App) -> String {
        match self {
            Role::Main => "effort".to_string(),
            Role::Small => SMALL_EFFORT.to_string(),
            Role::Execute => EXECUTE_EFFORT.to_string(),
            Role::Plugged(at) => plugged(app, at).effort_key(),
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
            Role::Plugged(at) => tr!("The {} model is now {}", plugged(app, at).name, model),
        }
    }

    pub(super) fn effort_set(self, app: &App, level: &str) -> String {
        match self {
            Role::Main => tr!("Main model effort set to {}", level),
            Role::Small => tr!("Small model effort set to {}", level),
            Role::Execute => tr!("Execute model effort set to {}", level),
            Role::Plugged(at) => tr!("{} model effort set to {}", plugged(app, at).name, level),
        }
    }
}
