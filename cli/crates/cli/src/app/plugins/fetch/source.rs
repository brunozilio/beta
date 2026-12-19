const GITHUB: &str = "https://github.com/";
const LONGEST_TAG: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Github {
        owner: String,
        repo: String,
        plugin: Option<String>,
        tag: Option<String>,
    },
    Git {
        url: String,
        tag: Option<String>,
    },
}

impl Source {
    pub fn tag(&self) -> Option<&str> {
        match self {
            Source::Github { tag, .. } | Source::Git { tag, .. } => tag.as_deref(),
        }
    }

    pub fn plugin(&self) -> Option<&str> {
        match self {
            Source::Github { plugin, .. } => plugin.as_deref(),
            Source::Git { .. } => None,
        }
    }

    pub fn offers(&self, name: &str) -> Result<(), String> {
        match self.plugin() {
            Some(plugin) if plugin != name => Err(format!(
                "{} holds the plugin {name} instead of {plugin}; it was not installed",
                self.shown()
            )),
            _ => Ok(()),
        }
    }

    pub fn url(&self) -> String {
        match self {
            Source::Github { owner, repo, .. } => format!("{GITHUB}{owner}/{repo}.git"),
            Source::Git { url, .. } => url.clone(),
        }
    }

    pub fn shown(&self) -> String {
        let place = match self {
            Source::Github {
                owner,
                repo,
                plugin: Some(plugin),
                ..
            } => format!("{owner}/{repo}/{plugin}"),
            Source::Github { owner, repo, .. } => format!("{owner}/{repo}"),
            Source::Git { url, .. } => url.clone(),
        };
        match self.tag() {
            Some(tag) => format!("{place}@{tag}"),
            None => place,
        }
    }

    pub fn untagged(&self) -> Source {
        match self {
            Source::Github {
                owner,
                repo,
                plugin,
                ..
            } => Source::Github {
                owner: owner.clone(),
                repo: repo.clone(),
                plugin: plugin.clone(),
                tag: None,
            },
            Source::Git { url, .. } => Source::Git {
                url: url.clone(),
                tag: None,
            },
        }
    }
}

fn owner(name: &str) -> bool {
    let fits = !name.is_empty() && name.len() <= 39;
    let chars = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    fits && chars && !name.starts_with('-')
}

fn repo(name: &str) -> bool {
    let fits = !name.is_empty() && name.len() <= 100;
    let chars = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    fits && chars && !name.starts_with(['-', '.'])
}

fn tag(text: &str) -> Result<String, String> {
    let chars = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'));
    let fits = !text.is_empty() && text.len() <= LONGEST_TAG;
    if !fits || !chars || text.starts_with(['-', '.']) || text.contains("..") {
        return Err(format!(
            "{text} is not a tag; a tag holds only letters, digits, -, _, . and +, such as v1.2.0"
        ));
    }
    Ok(text.to_string())
}

fn split(spec: &str) -> Result<(&str, Option<String>), String> {
    let after = spec.strip_prefix("https://").unwrap_or(spec);
    match after.rfind('@') {
        Some(at) => {
            let cut = spec.len() - after.len() + at;
            Ok((&spec[..cut], Some(tag(&spec[cut + 1..])?)))
        }
        None => Ok((spec, None)),
    }
}

fn github(place: &str, tag: Option<String>) -> Option<Source> {
    let place = place.strip_prefix(GITHUB).unwrap_or(place);
    let place = place.strip_suffix(".git").unwrap_or(place);
    let (owner_name, rest) = place.trim_end_matches('/').split_once('/')?;
    let (repo_name, plugin) = match rest.split_once('/') {
        Some((repo_name, plugin)) => (repo_name, Some(plugin)),
        None => (rest, None),
    };
    let named = owner(owner_name) && repo(repo_name) && plugin.is_none_or(repo);
    named.then(|| Source::Github {
        owner: owner_name.to_string(),
        repo: repo_name.to_string(),
        plugin: plugin.map(str::to_string),
        tag,
    })
}

fn git(place: &str, tag: Option<String>) -> Result<Source, String> {
    let rest = place.strip_prefix("https://").ok_or_else(|| {
        format!("{place} is not a plugin source; name it as owner/repo, owner/repo/plugin or an https:// git address")
    })?;
    let chars = rest
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '~' | ':'));
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let climbs = path.split('/').any(|part| part == ".." || part == ".");
    if !chars || host.is_empty() || path.is_empty() || climbs || host.contains('@') {
        return Err(format!(
            "{place} is not an address a plugin is cloned from; give https://host/path with letters, digits, -, _, . and /"
        ));
    }
    Ok(Source::Git {
        url: place.to_string(),
        tag,
    })
}

pub fn parse(spec: &str) -> Result<Source, String> {
    let spec = spec.trim();
    if spec.starts_with('-') || spec.chars().any(char::is_whitespace) {
        return Err(format!(
            "{spec} is not a plugin source; name it as owner/repo[/plugin][@tag] or an https:// git address"
        ));
    }
    let (place, tag) = split(spec)?;
    let on_github = place.starts_with(GITHUB) || !place.contains("://");
    match (on_github, github(place, tag.clone())) {
        (_, Some(found)) => Ok(found),
        (true, None) if !place.starts_with(GITHUB) => Err(format!(
            "{place} is not a GitHub repository; name it as owner/repo, such as acme/provider-claude, or owner/repo/plugin when it holds several"
        )),
        _ => git(place, tag),
    }
}

#[cfg(test)]
mod tests;
