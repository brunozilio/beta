mod read;
mod signin;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

pub use read::{preset, watching};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    pub key: String,
    pub header: String,
    pub title: String,
    pub secret: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Handed {
    pub ports: (u16, u16),
    pub opens: String,
    pub query: (String, String),
    pub status: String,
    pub told: String,
    pub path: String,
    pub field: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppSession {
    pub site: String,
    pub start: String,
    pub asked: String,
    pub grant: String,
    pub caught: String,
    pub redeem: String,
    pub state: String,
    pub user: String,
    pub renames: Vec<(String, String)>,
    pub key: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Signin {
    #[default]
    None,
    Mcp(Vec<(String, String)>),
    Handed(Handed),
    Session(AppSession),
    Gh,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    pub label: String,
    pub mark: String,
    pub url: String,
    pub example: String,
    pub token: String,
    pub user: String,
    pub header: String,
    pub scheme: String,
    pub headers: Vec<(String, String)>,
    pub places: Vec<(String, String)>,
    pub site: String,
    pub browser: String,
    pub asks: Vec<Ask>,
    pub signin: Signin,
    pub signin_label: String,
    pub token_label: String,
    pub gateway: String,
    pub routes: Vec<(String, String)>,
    pub probes: Vec<(String, String)>,
    pub about: String,
}

impl Preset {
    pub fn hosted(&self) -> bool {
        self.token.is_empty() && matches!(self.signin, Signin::Mcp(_))
    }

    pub fn servers(&self) -> Vec<&str> {
        let own = self.hosted().then_some(self.url.as_str());
        let signs = match &self.signin {
            Signin::Mcp(servers) => servers.as_slice(),
            _ => &[],
        };
        let signs = signs.iter().map(|(_, url)| url.as_str());
        let all = own.into_iter().chain(signs);
        all.filter(|url| !url.is_empty()).collect()
    }

    pub fn at<'a>(&'a self, given: &'a str) -> &'a str {
        match given {
            "" => &self.url,
            given => given,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watching {
    pub service: String,
    pub name: String,
    pub label: String,
    pub path: String,
    pub items: String,
    pub key: String,
    pub title: String,
    pub prompt: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub presets: Vec<Preset>,
    pub watches: Vec<Watching>,
}

impl Catalog {
    pub fn find(&self, name: &str) -> Option<Preset> {
        self.presets.iter().find(|each| each.name == name).cloned()
    }

    pub fn watching(&self, service: &str) -> Option<Watching> {
        let found = self.watches.iter().find(|each| each.service == service);
        found.cloned()
    }

    pub fn add(&mut self, preset: Preset) -> Result<(), String> {
        if self.find(&preset.name).is_some() {
            return Err(format!(
                "another plugin already offers a service named {}",
                preset.name
            ));
        }
        self.presets.push(preset);
        Ok(())
    }

    pub fn watch(&mut self, watching: Watching) -> Result<(), String> {
        if self.watches.iter().any(|each| each.name == watching.name) {
            return Err(format!(
                "another plugin already offers a watch named {}",
                watching.name
            ));
        }
        self.watches.push(watching);
        Ok(())
    }

    pub fn secrets(&self) -> Vec<String> {
        let named = self.presets.iter().flat_map(|each| {
            let session = match &each.signin {
                Signin::Session(session) => session.key.as_str(),
                _ => "",
            };
            [each.token.as_str(), each.user.as_str(), session]
        });
        let headers = self.presets.iter().flat_map(|each| each.headers.iter());
        let headers = headers.filter_map(|(_, value)| value.strip_prefix('$'));
        named
            .chain(headers)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect()
    }
}
