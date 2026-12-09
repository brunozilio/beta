use crate::jv::{Jv, parse};
use crate::support::flow::post;
use crate::support::oauth::{self, Reply, form, form_request};
use crate::support::{bearer, integer, text_field};
use json::Value;
use sdk::{Ctx, Form, TokenAnswer, Tokens};

const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const MAX_INTERVAL: u64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub repo: String,
    pub quant: Option<String>,
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-')
}

fn is_repo(text: &str) -> bool {
    let Some((owner, name)) = text.split_once('/') else {
        return false;
    };
    let fits = |part: &str| !part.is_empty() && part.bytes().all(word);
    fits(owner) && fits(name)
}

fn without_host(text: &str) -> &str {
    let lower = text.to_lowercase();
    for scheme in ["https://", "http://"] {
        let Some(rest) = lower.strip_prefix(scheme) else {
            continue;
        };
        let rest = rest.strip_prefix("www.").unwrap_or(rest);
        if let Some(path) = rest.strip_prefix("huggingface.co/") {
            return &text[text.len() - path.len()..];
        }
    }
    text
}

fn without_page(text: &str) -> &str {
    ["/tree/", "/blob/", "/resolve/"]
        .iter()
        .filter_map(|marker| text.find(marker))
        .min()
        .map_or(text, |at| &text[..at])
}

pub fn wanted(raw: &str) -> Result<Wanted, String> {
    let typed = raw.trim();
    if typed.is_empty() {
        return Err("say which Hugging Face model to run, as owner/repo".to_string());
    }
    let bare = without_page(without_host(typed)).trim_end_matches('/');
    let mut parts = bare.split(':');
    let repo = parts.next().unwrap_or("");
    if !is_repo(repo) {
        return Err(format!(
            "{typed} is not a Hugging Face model; write it as owner/repo"
        ));
    }
    let quant = parts
        .next()
        .map(str::trim)
        .filter(|quant| !quant.is_empty())
        .map(str::to_string);
    Ok(Wanted {
        repo: repo.to_string(),
        quant,
    })
}

pub fn authorization(token: &str) -> Vec<(String, String)> {
    if token.is_empty() {
        Vec::new()
    } else {
        vec![bearer(token)]
    }
}

pub fn whoami(ctx: &Ctx, token: &str) -> Result<String, String> {
    let url = format!("{}/api/whoami-v2", ctx.settings.get("hub"));
    let reached = ctx.http.get(&url, &authorization(token))?;
    if reached.status == 401 {
        return Err("Hugging Face refused the sign-in; try again".to_string());
    }
    if reached.status != 200 {
        return Err(format!(
            "Hugging Face answered HTTP {} when checking the sign-in",
            reached.status
        ));
    }
    parse(&reached.body)
        .and_then(|value| text_field(&value, "name"))
        .ok_or_else(|| "Hugging Face did not say who signed in".to_string())
}

pub fn refresh(ctx: &Ctx, previous: &Tokens) -> Option<Form> {
    if previous.refresh_token.is_empty() {
        return None;
    }
    Some(form_request(
        &format!("{}/oauth/token", ctx.settings.get("hub")),
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &previous.refresh_token),
            ("client_id", ctx.settings.get("client_id")),
        ],
    ))
}

pub fn tokens(answer: &TokenAnswer) -> Result<Tokens, String> {
    oauth::standard(&Reply {
        status: answer.status,
        body: answer.body,
        previous: answer.previous,
        email: None,
        now_ms: answer.now_ms,
    })
}

struct DeviceCode {
    device_code: String,
    user_code: String,
    open: String,
    interval: u64,
    expires_in: u64,
}

fn device(status: u16, body: &str) -> Result<DeviceCode, String> {
    let failed = || format!("Hugging Face refused the device sign-in (HTTP {status}); try again");
    if status != 200 {
        return Err(failed());
    }
    let value = parse(body).ok_or_else(failed)?;
    let open = text_field(&value, "verification_uri_complete")
        .or_else(|| text_field(&value, "verification_uri"))
        .ok_or_else(failed)?;
    if !open.starts_with("https://") {
        return Err(failed());
    }
    Ok(DeviceCode {
        device_code: text_field(&value, "device_code").ok_or_else(failed)?,
        user_code: text_field(&value, "user_code").ok_or_else(failed)?,
        open,
        interval: integer(&value, "interval").unwrap_or(5).max(1),
        expires_in: integer(&value, "expires_in").unwrap_or(900).max(60),
    })
}

enum Poll {
    Granted,
    Pending,
    Slow,
}

fn polled(status: u16, body: &str) -> Result<Poll, String> {
    let value = parse(body).unwrap_or(Value::Null);
    if status == 200 && text_field(&value, "access_token").is_some() {
        return Ok(Poll::Granted);
    }
    let error = value.at("error");
    if error.as_str() == Some("authorization_pending") || (status >= 500 && *error == Value::Null) {
        return Ok(Poll::Pending);
    }
    match error.as_str() {
        Some("slow_down") => Ok(Poll::Slow),
        Some("access_denied") => Err("the Hugging Face sign-in was denied".to_string()),
        Some("expired_token") => {
            Err("the Hugging Face code expired before it was approved".to_string())
        }
        Some(other) => Err(text_field(&value, "error_description").unwrap_or(other.to_string())),
        None => Ok(Poll::Pending),
    }
}

fn approved(ctx: &Ctx, code: &DeviceCode) -> Result<(u16, String), String> {
    let step = Form {
        url: format!("{}/oauth/token", ctx.settings.get("hub")),
        content_type: "application/x-www-form-urlencoded",
        body: form(&[
            ("grant_type", GRANT),
            ("device_code", &code.device_code),
            ("client_id", ctx.settings.get("client_id")),
        ]),
    };
    let (mut pause, mut waited) = (code.interval, 0);
    loop {
        if waited >= code.expires_in {
            return Err("the Hugging Face code expired before it was approved".to_string());
        }
        ctx.clock.sleep(pause);
        waited += pause;
        let Ok(reached) = post(ctx, &step) else {
            continue;
        };
        match polled(reached.status, &reached.body)? {
            Poll::Granted => return Ok((reached.status, reached.body)),
            Poll::Pending => {}
            Poll::Slow => pause = (pause + 5).min(MAX_INTERVAL),
        }
    }
}

pub fn signed_in(ctx: &Ctx) -> Result<Tokens, String> {
    let start = Form {
        url: format!("{}/oauth/device", ctx.settings.get("hub")),
        content_type: "application/x-www-form-urlencoded",
        body: form(&[("client_id", ctx.settings.get("client_id"))]),
    };
    let reached = post(ctx, &start)?;
    let code = device(reached.status, &reached.body)?;
    ctx.browser.open(&code.open, Some(&code.user_code))?;
    let (status, body) = approved(ctx, &code)?;
    tokens(&TokenAnswer {
        status,
        body: &body,
        previous: None,
        now_ms: ctx.clock.now_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Wanted, wanted};

    fn want(text: &str) -> Result<Wanted, String> {
        wanted(text)
    }

    #[test]
    fn a_model_is_owner_slash_repo_with_an_optional_quantization() {
        let plain = Wanted {
            repo: "owner/M-GGUF".to_string(),
            quant: None,
        };
        assert_eq!(want("owner/M-GGUF"), Ok(plain.clone()));
        assert_eq!(
            want(" https://huggingface.co/owner/M-GGUF/tree/main/ "),
            Ok(plain.clone())
        );
        assert_eq!(want("http://www.HuggingFace.co/owner/M-GGUF/"), Ok(plain));
        assert_eq!(
            want("owner/Big-GGUF:q8_0"),
            Ok(Wanted {
                repo: "owner/Big-GGUF".to_string(),
                quant: Some("q8_0".to_string())
            })
        );
        assert_eq!(want("o/A:").map(|each| each.quant), Ok(None));
        for bad in ["", "   ", "owner", "a/b/c", "a b/c", "/x", "x/"] {
            assert!(want(bad).is_err(), "{bad}");
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

pub fn files(ctx: &Ctx, token: &str, repo: &str) -> Result<Vec<File>, String> {
    let url = format!("{}/api/models/{repo}?blobs=true", ctx.settings.get("hub"));
    let reached = ctx.http.get(&url, &authorization(token))?;
    match reached.status {
        401 | 403 => {
            return Err(format!(
                "{repo} is gated or private: accept its terms on Hugging Face and sign in with a token that can read it"
            ));
        }
        404 => return Err(format!("there is no model {repo} on Hugging Face")),
        200 => {}
        other => {
            return Err(format!("Hugging Face answered HTTP {other} for {repo}"));
        }
    }
    let value = parse(&reached.body).unwrap_or(Value::Null);
    Ok(value
        .list("siblings")
        .iter()
        .filter(|item| !item.text("rfilename").is_empty())
        .map(|item| {
            let size = |value: &Value| value.as_f64().filter(|n| *n >= 0.0).map(|n| n as u64);
            File {
                name: item.text("rfilename").to_string(),
                size: size(item.at("lfs").at("size")).or_else(|| size(item.at("size"))),
                sha256: text_field(item.at("lfs"), "sha256"),
            }
        })
        .collect())
}
