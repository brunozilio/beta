use super::{Session, effort_of, small_effort_of, split};
use sdk::settings::{KEY_VARIABLE, TOKEN_VARIABLE};

const DEFAULT_STYLE: &str = "default";
const DEFAULT_LANGUAGE: &str = "default";
const LANGUAGE_CHARS: usize = 40;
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

    pub fn skills(&self) -> Vec<(&str, &str)> {
        self.parts
            .skills
            .iter()
            .filter(|skill| skill.user_invocable())
            .map(|skill| (skill.name(), skill.description()))
            .collect()
    }

    pub fn agents(&self) -> Vec<(&str, &str)> {
        self.parts
            .agents
            .iter()
            .skip(1)
            .map(|agent| (agent.name(), agent.description()))
            .collect()
    }

    pub fn skill(&self, name: &str) -> Option<&str> {
        let found = self.parts.skills.iter().find(|skill| skill.name() == name);
        let found = found.filter(|skill| skill.user_invocable());
        found.map(|skill| skill.instructions())
    }

    pub fn arm(&self, skill: &str) {
        runtime::held(&self.gate).arm(skill);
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

    pub fn language(&self) -> &str {
        match self.saved.language.as_str() {
            "" => DEFAULT_LANGUAGE,
            chosen => chosen,
        }
    }

    pub fn in_background(&mut self) {
        self.background = true;
    }

    pub fn set_language(&mut self, language: &str) -> Result<(), String> {
        let language = language.trim();
        if !is_language(language) {
            return Err(format!(
                "`{language}` is not a language name; give one in up to {LANGUAGE_CHARS} letters, such as Portuguese, or {DEFAULT_LANGUAGE}"
            ));
        }
        self.saved.language = if language.eq_ignore_ascii_case(DEFAULT_LANGUAGE) {
            String::new()
        } else {
            language.to_string()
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

    pub fn coding(&self) -> bool {
        self.saved.code_mode != Some(false)
    }

    pub fn set_coding(&mut self, on: bool) -> Result<(), String> {
        self.saved.code_mode = Some(on);
        self.save()
    }

    pub fn small_model(&self) -> &str {
        &self.saved.small_model
    }

    pub fn set_small_model(&mut self, model: &str) -> Result<(), String> {
        self.check_tiered(model)?;
        self.saved.small_model = model.to_string();
        self.save()
    }

    pub fn execute_model(&self) -> &str {
        &self.saved.execute_model
    }

    pub fn set_execute_model(&mut self, model: &str) -> Result<(), String> {
        self.check_tiered(model)?;
        self.saved.execute_model = model.to_string();
        self.save()
    }

    pub fn review_model(&self) -> &str {
        &self.saved.review_model
    }

    pub fn set_review_model(&mut self, model: &str) -> Result<(), String> {
        self.check_tiered(model)?;
        self.saved.review_model = model.to_string();
        self.save()
    }

    fn check_tiered(&self, model: &str) -> Result<(), String> {
        if model.is_empty() {
            return Ok(());
        }
        let (provider, _) = split(model)
            .map_err(|_| format!("`{model}` is not a model id; they look like provider:model"))?;
        self.parts.provider(provider).map(|_| ())
    }

    pub fn small_effort(&self) -> &str {
        small_effort_of(&self.saved)
    }

    pub fn set_small_effort(&mut self, effort: &str) -> Result<(), String> {
        self.saved.small_effort = effort.to_string();
        self.save()
    }

    pub fn set_effort(&mut self, effort: &str) -> Result<(), String> {
        self.saved.effort = effort.to_string();
        self.save()
    }

    pub fn set_model(&mut self, model: &str) -> Result<(), String> {
        self.check_connected(model)?;
        self.saved.model = model.to_string();
        self.save()
    }

    pub fn pin(&mut self, model: Option<&str>, effort: Option<&str>) -> Result<(), String> {
        let model = model.unwrap_or(&self.saved.model).to_string();
        let effort = effort.unwrap_or(&self.saved.effort).to_string();
        self.check_connected(&model)?;
        self.saved.pin(&model, &effort);
        Ok(())
    }

    fn check_connected(&self, model: &str) -> Result<(), String> {
        let (provider, _) = split(model)
            .map_err(|_| format!("`{model}` is not a model id; they look like provider:model"))?;
        self.parts.provider(provider)?;
        let named = [KEY_VARIABLE, TOKEN_VARIABLE].map(|key| self.setting(provider, key));
        let named: Vec<&str> = named.iter().map(String::as_str).collect();
        let variable = named.into_iter().filter(|name| !name.is_empty());
        let variable = variable.collect::<Vec<_>>().join(" or ");
        match (self.saved.config(provider), variable.as_str()) {
            (Some(_), _) => Ok(()),
            (None, "") => Err(format!("{provider} is not connected yet; connect it first")),
            (None, variable) => Err(format!(
                "{provider} is not connected yet; connect it first or set {variable}"
            )),
        }
    }

    pub fn connectors(&self) -> &[json::Value] {
        self.saved.connectors()
    }

    pub fn set_connectors(&mut self, connectors: Vec<json::Value>) -> Result<(), String> {
        self.saved.set_connectors(connectors);
        self.save()
    }

    pub fn section(&self, key: &str) -> Option<&json::Value> {
        self.saved.section(key)
    }

    pub fn set_section(&mut self, key: &str, value: Option<json::Value>) -> Result<(), String> {
        self.saved.set_section(key, value)?;
        self.save()
    }

    pub fn settings_location(&self) -> String {
        self.host.store.location()
    }
}

fn is_language(name: &str) -> bool {
    let letters = name
        .chars()
        .all(|c| c.is_alphabetic() || c == ' ' || c == '-');
    letters && name.chars().count() <= LANGUAGE_CHARS
}
