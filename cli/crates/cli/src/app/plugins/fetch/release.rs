use json::Value;
use sdk::ports::Http;

const API: &str = "https://api.github.com/repos";
const DOWNLOADS: &str = "https://github.com/";
pub const CHECKSUMS: &str = "checksums.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub notes: String,
    pub assets: Vec<Asset>,
}

pub fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x64"),
        ("linux", "aarch64") => Some("linux-arm64"),
        ("macos", "x86_64") => Some("darwin-x64"),
        ("macos", "aarch64") => Some("darwin-arm64"),
        _ => None,
    }
}

fn asset(entry: &Value, owner: &str, repo: &str) -> Option<Asset> {
    let name = entry.get("name").and_then(Value::as_str)?;
    let url = entry.get("browser_download_url").and_then(Value::as_str)?;
    let ours = format!("{DOWNLOADS}{owner}/{repo}/releases/download/");
    url.starts_with(&ours).then(|| Asset {
        name: name.to_string(),
        url: url.to_string(),
    })
}

fn read(body: &str, owner: &str, repo: &str) -> Result<Release, String> {
    let value = json::parse(body).map_err(|error| format!("GitHub answered {error}"))?;
    let tag = value.get("tag_name").and_then(Value::as_str);
    let tag = tag.ok_or("GitHub answered a release without its tag")?;
    let listed = value
        .get("assets")
        .and_then(Value::as_array)
        .unwrap_or_default();
    Ok(Release {
        tag: tag.to_string(),
        notes: value
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        assets: listed
            .iter()
            .filter_map(|each| asset(each, owner, repo))
            .collect(),
    })
}

pub fn found(
    http: &dyn Http,
    (owner, repo): (&str, &str),
    tag: Option<&str>,
) -> Result<Option<Release>, String> {
    let which = match tag {
        Some(tag) => format!("tags/{tag}"),
        None => "latest".to_string(),
    };
    let url = format!("{API}/{owner}/{repo}/releases/{which}");
    let headers = vec![
        (
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        ),
        ("User-Agent".to_string(), sys::brand::name().to_string()),
    ];
    let reply = http.get(&url, &headers)?;
    match reply.status {
        200 => read(&reply.body, owner, repo).map(Some),
        404 => Ok(None),
        status => Err(format!(
            "GitHub answered {status} for the releases of {owner}/{repo}; try again in a while"
        )),
    }
}

pub fn chosen<'a>(
    release: &'a Release,
    plugin: Option<&str>,
    platform: &str,
) -> Option<(&'a Asset, &'a Asset)> {
    let ending = format!("-{platform}.tar.gz");
    let mut archives = release.assets.iter().filter(|each| match plugin {
        Some(plugin) => each.name == format!("{plugin}{ending}"),
        None => each.name.ends_with(&ending),
    });
    let archive = archives.next()?;
    let checksums = release.assets.iter().find(|each| each.name == CHECKSUMS)?;
    archives.next().is_none().then_some((archive, checksums))
}

#[cfg(test)]
mod tests;
