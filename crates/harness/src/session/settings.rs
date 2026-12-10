use super::{Session, effort_of, split};

const DEFAULT_STYLE: &str = "default";
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

impl<'a> Session<'a> {
    pub fn mode(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.mode)
    }

    pub fn modes(&self) -> Vec<(&'static str, &'static str)> {
        self.parts
            .modes
            .iter()
            .map(|mode| (mode.name(), mode.footer()))
            .collect()
    }

    pub fn skills(&self) -> Vec<(&'static str, &'static str)> {
        self.parts
            .skills
            .iter()
            .map(|skill| (skill.name(), skill.description()))
            .collect()
    }

    pub fn skill(&self, name: &str) -> Option<&'static str> {
        let found = self.parts.skills.iter().find(|skill| skill.name() == name);
        found.map(|skill| skill.instructions())
    }

    pub fn model(&self) -> &str {
        &self.saved.model
    }

    pub fn effort(&self) -> &str {
        effort_of(&self.saved)
    }

    pub fn styles(&self) -> Vec<(&'static str, &'static str)> {
        let styles = self.parts.styles.iter();
        styles
            .map(|style| (style.name(), style.description()))
            .collect()
    }

    pub fn style(&self) -> &str {
        match self.parts.style(&self.saved.style) {
            Some(style) => style.name(),
            None => DEFAULT_STYLE,
        }
    }

    pub fn set_style(&mut self, name: &str) -> Result<(), String> {
        if name != DEFAULT_STYLE && self.parts.style(name).is_none() {
            let mut known = vec![DEFAULT_STYLE];
            known.extend(self.parts.styles.iter().map(|style| style.name()));
            return Err(format!(
                "there is no style named {name}; use one of: {}",
                known.join(", ")
            ));
        }
        self.saved.style = if name == DEFAULT_STYLE {
            String::new()
        } else {
            name.to_string()
        };
        self.save()
    }

    pub fn advisor(&self) -> bool {
        self.saved.advisor
    }

    pub fn set_advisor(&mut self, on: bool) -> Result<(), String> {
        self.saved.advisor = on;
        self.save()
    }

    pub fn role_model(&self, role: &str) -> &str {
        match role {
            "small" => &self.saved.small_model,
            "large" => &self.saved.large_model,
            _ => &self.saved.model,
        }
    }

    pub fn set_role_model(&mut self, role: &str, model: &str) -> Result<(), String> {
        if !model.is_empty() {
            let (provider, _) = split(model).map_err(|_| {
                format!("`{model}` is not a model id; they look like provider:model")
            })?;
            self.parts.provider(provider)?;
        }
        match role {
            "small" => self.saved.small_model = model.to_string(),
            "large" => self.saved.large_model = model.to_string(),
            other => return Err(format!("there is no {other} model; use small or large")),
        }
        self.save()
    }

    pub fn set_effort(&mut self, effort: &str) -> Result<(), String> {
        self.saved.effort = effort.to_string();
        self.save()
    }

    pub fn set_model(&mut self, model: &str) -> Result<(), String> {
        let (provider, _) = split(model)
            .map_err(|_| format!("`{model}` is not a model id; they look like provider:model"))?;
        self.parts.provider(provider)?;
        if self.saved.config(provider).is_none() {
            return Err(format!("{provider} is not connected yet; connect it first"));
        }
        self.saved.model = model.to_string();
        self.save()
    }

    pub fn connectors(&self) -> &[json::Value] {
        self.saved.connectors()
    }

    pub fn set_connectors(&mut self, connectors: Vec<json::Value>) -> Result<(), String> {
        self.saved.set_connectors(connectors);
        self.save()
    }

    pub fn config_path(&self) -> String {
        format!("{}/config.json", self.host.home)
    }
}
