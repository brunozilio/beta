use crate::kiro::encode::region_name;
use sdk::Ctx;

const ISSUER: &str = "identitycenter.amazonaws.com";
const INSTANCE: &str = "ssoins-";
const SHOWN: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Center {
    Anywhere,
    In(String),
}

pub fn aws_region(text: &str) -> bool {
    text.len() <= 32 && text.contains('-') && region_name(text)
}

fn label(text: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    !text.is_empty() && text.bytes().all(plain)
}

fn within(region: &str) -> Option<Center> {
    aws_region(region).then(|| Center::In(region.to_string()))
}

fn instance(text: &str) -> bool {
    text.len() > INSTANCE.len() && text.starts_with(INSTANCE)
}

fn placed(host: &str, path: &str) -> Option<Center> {
    let labels: Vec<&str> = host.split('.').collect();
    match labels.as_slice() {
        [_, "awsapps", "com"] => Some(Center::Anywhere),
        ["start", "us-gov-home", "awsapps", "com"] => Some(Center::Anywhere),
        ["start", region, "us-gov-home", "awsapps", "com"] => within(region),
        [name, region, "portal", "amazonaws", "com"] if instance(name) => within(region),
        [name, "portal", region, "app", "aws"] if instance(name) => within(region),
        _ if host == ISSUER && instance(path.trim_start_matches('/')) => Some(Center::Anywhere),
        _ => None,
    }
}

pub fn center(start_url: &str) -> Option<Center> {
    let rest = start_url.strip_prefix("https://")?;
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(cut);
    let plain = !start_url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace());
    (plain && host.split('.').all(label))
        .then(|| placed(host, path))
        .flatten()
}

pub fn named(start_url: &str) -> String {
    let rest = start_url.strip_prefix("https://").unwrap_or(start_url);
    let whole = rest.find(['?', '#']).unwrap_or(rest.len());
    let host = rest.find('/').unwrap_or(whole).min(whole);
    let shown = match &rest[..host] == ISSUER {
        true => &rest[..whole],
        false => &rest[..host],
    };
    shown.chars().take(SHOWN).collect()
}

pub fn checked(start_url: &str, region: &str, configured: bool) -> Result<(), String> {
    if !start_url.starts_with("https://") {
        return Err(format!(
            "the organization's start URL is not https: {start_url}"
        ));
    }
    let found = center(start_url).ok_or_else(|| match configured {
        true => format!(
            "{start_url} in the setting idc_start_url is not an AWS IAM Identity Center start URL such as https://<name>.awsapps.com/start; fix the setting and sign in again"
        ),
        false => format!(
            "{start_url} is not an AWS IAM Identity Center start URL such as https://<name>.awsapps.com/start, so the sign-in stopped before reaching it; check the start URL on the \"Your organization\" option and try again"
        ),
    })?;
    if !aws_region(region) {
        return Err(format!("`{region}` is not an AWS region"));
    }
    match found {
        Center::In(named) if named != region => Err(format!(
            "the start URL {start_url} belongs to the AWS region {named}, not {region}, so the sign-in stopped before reaching it; check the region and try again"
        )),
        _ => Ok(()),
    }
}

pub fn pinned(ctx: &Ctx) -> Result<Option<(String, String)>, String> {
    let start_url = ctx.settings.get("idc_start_url").trim();
    let region = ctx.settings.get("idc_region").trim();
    if start_url.is_empty() && region.is_empty() {
        return Ok(None);
    }
    if start_url.is_empty() || region.is_empty() {
        return Err(
            "the settings idc_start_url and idc_region go together; set both or neither and sign in again"
                .to_string(),
        );
    }
    checked(start_url, region, true)?;
    Ok(Some((start_url.to_string(), region.to_string())))
}

#[cfg(test)]
mod tests;
