use super::veracode::keys;
use super::{Kind, Service, field};
use crate::tools::connector::grant;
use json::Value;
use sdk::ports::Files;

const LOCAL: [&str; 2] = ["http://localhost", "http://127.0.0.1"];

fn named(name: &str) -> bool {
    let plain =
        |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_';
    !name.is_empty() && name.chars().all(plain)
}

fn headers(
    value: &Value,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<(String, String)>, String> {
    let read = |key: &str| match field(value, key) {
        "" => Ok(None),
        name => match variable(name).filter(|found| !found.is_empty()) {
            Some(found) => Ok(Some(found)),
            None => Err(format!(
                "the {name} variable is not set; set it and start again"
            )),
        },
    };
    let mut extra = Vec::new();
    let named = value.get("headers").and_then(Value::as_object);
    for (name, given) in named.unwrap_or_default() {
        let given = given.as_str().unwrap_or("");
        let sent = match given.strip_prefix('$') {
            None => given.to_string(),
            Some(name) => variable(name)
                .filter(|found| !found.is_empty())
                .ok_or_else(|| format!("the {name} variable is not set; set it and start again"))?,
        };
        extra.push((name.clone(), sent));
    }
    if field(value, "scheme") == "veracode" || field(value, "auth") == "grant" {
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
    let named = ["token", "user"].map(|key| field(value, key));
    let headers = value.get("headers").and_then(Value::as_object);
    let headers = headers.unwrap_or_default().iter();
    let headers = headers.filter_map(|(_, given)| given.as_str()?.strip_prefix('$'));
    let all = named.into_iter().chain(headers);
    all.filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn service(
    value: &Value,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Service, String> {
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
    Ok(Service {
        name: name.to_string(),
        kind,
        url: url.trim_end_matches('/').to_string(),
        about: field(value, "about").to_string(),
        headers: headers(value, variable).and_then(|found| keys(value, variable).map(|_| found)),
        keys: keys(value, variable).ok().flatten(),
        signs_in: field(value, "auth") == "grant",
        header: field(value, "header").to_string(),
        grant: None,
        store: String::new(),
    })
}

pub fn load(
    files: &dyn Files,
    path: &str,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Service>, String> {
    if !files.exists(path) {
        return Ok(Vec::new());
    }
    let config = json::parse(&files.read(path)?)
        .map_err(|error| format!("{path} is not valid JSON ({error}); fix or delete it"))?;
    let listed = match config.get("connectors") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(listed)) => listed,
        Some(_) => return Err(format!("{path}: `connectors` must be a list")),
    };
    let store = grant::store(path);
    let services = listed.iter().map(|each| {
        let mut service = service(each, variable)?;
        if service.signs_in {
            service.grant = grant::of(files, &store, &service.name)?;
            service.store = store.clone();
        }
        Ok(service)
    });
    services
        .collect::<Result<Vec<Service>, String>>()
        .map_err(|error| format!("{path}: {error}"))
}
#[cfg(test)]
mod tests {
    use crate::tools::connector::testing::{CONFIG, loaded, signed_tools};
    use testkit::{Rig, args};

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
