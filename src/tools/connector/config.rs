use super::{Kind, Service, Signed, field};
use crate::tools::connector::grant;
use crate::tools::connector::kept::{self, Kept};
use crate::tools::connector::oauth::{Credentials, Enterprise, Machine};
use json::Value;
use sdk::ports::{Environment, Vault};

const LOCAL: [&str; 2] = ["http://localhost", "http://127.0.0.1"];
const SIGNED_IN: [&str; 3] = ["grant", "client_credentials", "enterprise"];
const SECRETS: [&str; 8] = [
    "token",
    "user",
    "client_id",
    "client_secret",
    "assertion",
    "id_token",
    "idp_client_id",
    "idp_client_secret",
];

fn named(name: &str) -> bool {
    let plain =
        |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_';
    !name.is_empty() && name.chars().all(plain)
}

pub fn missing(name: &str) -> String {
    format!(
        "{name} is not known; connect the service again with /tools, or set the {name} variable"
    )
}

fn headers(value: &Value, env: &dyn Environment) -> Result<Vec<(String, String)>, String> {
    let read = |key: &str| match field(value, key) {
        "" => Ok(None),
        name => match env.var(name) {
            Some(found) => Ok(Some(found)),
            None => Err(missing(name)),
        },
    };
    let mut extra = Vec::new();
    let named = value.get("headers").and_then(Value::as_object);
    for (name, given) in named.unwrap_or_default() {
        let given = given.as_str().unwrap_or("");
        let sent = match given.strip_prefix('$') {
            None => given.to_string(),
            Some(name) => env.var(name).ok_or_else(|| missing(name))?,
        };
        extra.push((name.clone(), sent));
    }
    if !field(value, "scheme").is_empty() || SIGNED_IN.contains(&field(value, "auth")) {
        return Ok(extra);
    }
    let Some(token) = read("token")? else {
        return Ok(extra);
    };
    let header = match field(value, "header") {
        "" => "Authorization",
        header => header,
    };
    let secret = match (read("user")?, header) {
        (Some(user), _) => format!(
            "Basic {}",
            encoding::base64::encode(format!("{user}:{token}").as_bytes())
        ),
        (None, "Authorization") => format!("Bearer {token}"),
        (None, _) => token,
    };
    extra.insert(0, (header.to_string(), secret));
    Ok(extra)
}

pub fn variables(value: &Value) -> Vec<String> {
    let named = SECRETS.map(|key| field(value, key));
    let headers = value.get("headers").and_then(Value::as_object);
    let headers = headers.unwrap_or_default().iter();
    let headers = headers.filter_map(|(_, given)| given.as_str()?.strip_prefix('$'));
    let all = named.into_iter().chain(headers);
    all.filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

fn credentials(value: &Value, env: &dyn Environment) -> Result<Credentials, String> {
    let read = |key: &str| secret(value, env, key);
    let found = Credentials {
        client_id: read("client_id")?,
        client_secret: read("client_secret")?,
        assertion: read("assertion")?,
        scope: field(value, "scope").to_string(),
        token_url: field(value, "token_url").to_string(),
    };
    match found.client_secret.is_empty() && found.assertion.is_empty() {
        true => Err("it signs in as a program: name the variables of its client_id and client_secret, or of a signed assertion".to_string()),
        false => Ok(found),
    }
}

fn enterprise(value: &Value, env: &dyn Environment) -> Result<Enterprise, String> {
    let read = |key: &str| secret(value, env, key);
    let found = Enterprise {
        id_token: read("id_token")?,
        idp_token_url: field(value, "idp_token_url").to_string(),
        idp_client_id: read("idp_client_id")?,
        idp_client_secret: read("idp_client_secret")?,
        client_id: read("client_id")?,
        client_secret: read("client_secret")?,
        scope: field(value, "scope").to_string(),
        token_url: field(value, "token_url").to_string(),
        issuer: field(value, "issuer").to_string(),
    };
    match found.id_token.is_empty() || found.idp_token_url.is_empty() || found.client_id.is_empty() {
        true => Err("it signs in through the company's identity provider: give id_token, idp_token_url and client_id".to_string()),
        false => Ok(found),
    }
}

fn secret(value: &Value, env: &dyn Environment, key: &str) -> Result<String, String> {
    match field(value, key) {
        "" => Ok(String::new()),
        name => env.var(name).ok_or_else(|| missing(name)),
    }
}

fn signing(value: &Value, env: &dyn Environment) -> Result<Option<Signed>, String> {
    let scheme = field(value, "scheme");
    if scheme.is_empty() {
        return Ok(None);
    }
    let read = |key: &str| {
        let name = field(value, key);
        env.var(name).ok_or_else(|| missing(name))
    };
    Ok(Some(Signed {
        scheme: scheme.to_string(),
        user: read("user")?,
        secret: read("token")?,
    }))
}

fn machine(value: &Value, env: &dyn Environment) -> Result<Option<Machine>, String> {
    match field(value, "auth") {
        "client_credentials" => {
            credentials(value, env).map(|found| Some(Machine::Credentials(found)))
        }
        "enterprise" => enterprise(value, env).map(|found| Some(Machine::Enterprise(found))),
        _ => Ok(None),
    }
}

pub fn service(value: &Value, env: &dyn Environment) -> Result<Service, String> {
    let (name, url) = (field(value, "name"), field(value, "url"));
    let kind = match field(value, "kind") {
        "" | "rest" => Kind::Rest,
        "mcp" => Kind::Mcp,
        "browser" => Kind::Browser,
        other => {
            return Err(format!(
                "the connector {name} has the kind `{other}`; use rest, mcp or browser"
            ));
        }
    };
    if !named(name) {
        return Err(format!(
            "a connector is named `{name}`; use lower-case letters, digits and _"
        ));
    }
    let safe = url.starts_with("https://") || LOCAL.iter().any(|local| url.starts_with(local));
    if !safe {
        return Err(format!(
            "the connector {name} has the url `{url}`; it must start with https://"
        ));
    }
    let machine = machine(value, env);
    let headers = headers(value, env).and_then(|found| signing(value, env).map(|_| found));
    Ok(Service {
        name: name.to_string(),
        kind,
        url: url.trim_end_matches('/').to_string(),
        about: field(value, "about").to_string(),
        headers: headers.and_then(|found| machine.clone().map(|_| found)),
        signing: signing(value, env).ok().flatten(),
        signs_in: SIGNED_IN.contains(&field(value, "auth")),
        header: field(value, "header").to_string(),
        grant: None,
        machine: machine.ok().flatten(),
    })
}

pub fn load(
    config: &Value,
    env: &dyn Environment,
    vault: &dyn Vault,
) -> Result<Vec<Service>, String> {
    let listed = match config.get("connectors") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(listed)) => listed,
        Some(_) => return Err("the `connectors` setting must be a list; fix it".to_string()),
    };
    let services = listed.iter().map(|each| {
        let mut service = match field(each, "auth") {
            "kept" => {
                let values = kept::of(vault, field(each, "name"))?;
                service(each, &Kept { env, values })?
            }
            _ => service(each, env)?,
        };
        if service.signs_in {
            service.grant = grant::of(vault, &service.name)?;
        }
        Ok(service)
    });
    services
        .collect::<Result<Vec<Service>, String>>()
        .map_err(|error| format!("in the `connectors` setting, {error}"))
}

#[cfg(test)]
mod tests {
    use crate::tools::connector::kept;
    use crate::tools::connector::testing::{CONFIG, loaded, signed_tools};
    use testkit::{Memory, Rig, Shelf, args};

    #[test]
    fn a_kept_entry_signs_with_what_was_typed_and_a_missing_value_says_to_connect_again() {
        let vault = Shelf::default();
        let typed = [("JIRA_USER", "bot@corp.test"), ("JIRA_TOKEN", "typed")];
        let typed: Vec<(String, String)> = typed
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        kept::keep(&vault, "jira", &typed).unwrap();
        let config = json::parse(
            r#"{"connectors":[
            {"name":"jira","url":"https://api.atlassian.com/ex/jira/a1","token":"JIRA_TOKEN","user":"JIRA_USER","auth":"kept"},
            {"name":"datadog","url":"https://api.datadoghq.com","token":"DD_API_KEY","header":"DD-API-KEY",
             "headers":{"DD-APPLICATION-KEY":"$DD_APP_KEY"},"auth":"kept"}]}"#,
        )
        .unwrap();
        let services = super::load(&config, &Memory::default(), &vault).unwrap();
        let basic = encoding::base64::encode(b"bot@corp.test:typed");
        let signed = vec![("Authorization".to_string(), format!("Basic {basic}"))];
        assert_eq!(services[0].headers, Ok(signed));
        let missing = services[1].headers.clone().unwrap_err();
        assert!(
            missing.contains("DD_APP_KEY") && missing.contains("/tools"),
            "{missing}"
        );
    }

    #[test]
    fn each_service_is_signed_the_way_its_entry_says() {
        let services = loaded(CONFIG).unwrap();
        let header = |at: usize| services[at].headers.clone().unwrap();
        assert_eq!(services[0].url, "https://jira.test");
        assert_eq!(
            header(0),
            vec![("Authorization".into(), "Bearer s3cret".into())]
        );
        assert_eq!(
            header(1),
            vec![(
                "Authorization".into(),
                "Basic YW5hQGNvcnAudGVzdDpzM2NyZXQ=".into()
            )]
        );
        assert_eq!(header(2), vec![("X-Figma-Token".into(), "fig".into())]);
        assert!(header(3).is_empty());
        assert!(
            services[4]
                .headers
                .clone()
                .unwrap_err()
                .contains("ZEPHYR_TOKEN")
        );
    }

    #[test]
    fn an_entry_names_every_variable_it_reads_its_secrets_from() {
        let entry = json::parse(
            r#"{"name":"vc","url":"https://v.test","token":"VC_KEY","user":"VC_ID",
            "headers":{"X-Team":"core","X-Key":"$VC_HEADER"}}"#,
        )
        .unwrap();
        assert_eq!(
            super::variables(&entry),
            vec!["VC_KEY", "VC_ID", "VC_HEADER"]
        );
        let open = json::parse(r#"{"name":"open","url":"http://localhost:1"}"#).unwrap();
        assert!(super::variables(&open).is_empty());
    }

    #[test]
    fn a_bad_entry_is_refused_at_the_start_with_what_to_fix() {
        let plain = loaded(r#"{"connectors":[{"name":"jira","url":"http://jira.test"}]}"#);
        assert!(plain.unwrap_err().contains("must start with https://"));
        let name = loaded(r#"{"connectors":[{"name":"My Jira","url":"https://jira.test"}]}"#);
        assert!(name.unwrap_err().contains("lower-case"));
        assert!(
            loaded(r#"{"connectors":{}}"#)
                .unwrap_err()
                .contains("must be a list")
        );
    }

    #[test]
    fn extra_headers_are_sent_from_text_or_a_variable_and_replace_the_default_of_the_same_name() {
        let rig = Rig::new().http_says(200, "{}");
        let input = args(r#"{"service":"github","path":"/user"}"#);
        signed_tools()[0].run(&rig.ctx(), &input).unwrap();
        let calls = rig.http.calls.lock().unwrap();
        let sent = &calls[0].1;
        assert!(sent.contains(&("Authorization".into(), "Bearer s3cret".into())));
        assert!(sent.contains(&("X-Second".into(), "ana@corp.test".into())));
        let accepts: Vec<_> = sent.iter().filter(|(name, _)| name == "Accept").collect();
        assert_eq!(
            accepts,
            [&(
                "Accept".to_string(),
                "application/vnd.github+json".to_string()
            )]
        );
        let missing =
            r#"{"connectors":[{"name":"a","url":"https://a.test","headers":{"X":"$NOPE"}}]}"#;
        assert!(
            loaded(missing).unwrap()[0]
                .headers
                .clone()
                .unwrap_err()
                .contains("NOPE")
        );
    }
}
