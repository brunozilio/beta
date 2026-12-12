use super::{Kind, Service, Signed};
use crate::tools::connector::mcp::Conn;
use json::Value;
use sdk::ports::{Clock, Http, Random, Reply};
use sdk::{Signer, Signing, ToolCtx};
use std::sync::Arc;

const MAX_CHARS: usize = 30_000;
const ANSWER_CHARS: usize = 8_000;
const ANSWER_HINT: &str = "ask for fewer fields or a smaller page";
const LONGEST_FETCH: usize = 4_000_000;

pub struct Wire<'a> {
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub signers: &'a [Arc<dyn Signer>],
}

impl<'a> Wire<'a> {
    pub fn of(ctx: &'a ToolCtx, signers: &'a [Arc<dyn Signer>]) -> Wire<'a> {
        Wire {
            http: ctx.http,
            clock: ctx.clock,
            random: ctx.random,
            signers,
        }
    }
}

pub fn offered(http: &dyn Http, service: &Service) -> Result<Vec<Value>, String> {
    let headers = signed(service, &[])?;
    Conn::open(http, &service.url, &headers)?.tools()
}

pub fn reach(wire: &Wire, service: &Service, path: &str) -> Result<(), String> {
    let url = address(service, path)?;
    let headers = sealed(
        wire,
        service,
        ("GET", &url),
        &[("Accept", "application/json")],
    )?;
    answer(&wire.http.get(&url, &headers)?).map(|_| ())
}

pub fn fetched(wire: &Wire, service: &Service, path: &str) -> Result<String, String> {
    if service.kind != Kind::Rest {
        return Err(format!(
            "{} is not a REST service; a watch checks only REST services",
            service.name
        ));
    }
    let url = address(service, path)?;
    let accept = [("Accept", "application/json")];
    let headers = sealed(wire, service, ("GET", &url), &accept)?;
    let reply = wire.http.get(&url, &headers)?;
    match reply.status {
        200..=299 if reply.body.len() <= LONGEST_FETCH => Ok(reply.body),
        200..=299 => Err(format!(
            "{} answered more than {LONGEST_FETCH} bytes; ask for fewer items in the path",
            service.name
        )),
        status => Err(format!(
            "{} answered {status}:\n{}",
            service.name,
            clip(&reply.body)
        )),
    }
}

pub fn sealed(
    wire: &Wire,
    service: &Service,
    (method, url): (&str, &str),
    extra: &[(&str, &str)],
) -> Result<Vec<(String, String)>, String> {
    let mut headers = signed(service, extra)?;
    let Some(signed) = &service.signing else {
        return Ok(headers);
    };
    let signature = signature(wire, service, signed, (method, url))?;
    headers.push(("Authorization".to_string(), signature));
    Ok(headers)
}

fn signature(
    wire: &Wire,
    service: &Service,
    signed: &Signed,
    (method, url): (&str, &str),
) -> Result<String, String> {
    let signer = wire
        .signers
        .iter()
        .find(|each| each.scheme() == signed.scheme);
    let Some(signer) = signer else {
        return Err(format!(
            "{} signs its calls with the {} scheme, which no installed plugin offers; install the plugin that signs them with /plugins install <folder> and start again",
            service.name, signed.scheme
        ));
    };
    let nonce = wire.random.uuid().replace('-', "");
    let signing = Signing {
        method,
        url,
        user: &signed.user,
        secret: &signed.secret,
        now_ms: wire.clock.now_ms(),
        nonce: &nonce,
    };
    signer
        .sign(&signing)
        .map_err(|why| format!("{} could not sign the call: {why}", service.name))
}

pub fn address(service: &Service, path: &str) -> Result<String, String> {
    let odd = |letter: char| letter.is_whitespace() || letter.is_control();
    if !path.starts_with('/') || path.contains("://") || path.contains(odd) {
        return Err(format!(
            "`{path}` is not a path on {}; start it with / and leave the address of the service out",
            service.name
        ));
    }
    Ok(format!("{}{path}", service.url))
}

pub fn signed(service: &Service, extra: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
    let mut headers = service
        .headers
        .clone()
        .map_err(|why| format!("{} cannot be reached: {why}", service.name))?;
    match (&service.grant, service.signs_in) {
        (Some(grant), true) if service.header.is_empty() => {
            headers.push((
                "Authorization".to_string(),
                format!("Bearer {}", grant.access),
            ));
        }
        (Some(grant), true) => headers.push((service.header.clone(), grant.access.clone())),
        (None, true) => {
            return Err(format!(
                "{} is not signed in; the person connects it again with /tools",
                service.name
            ));
        }
        _ => {}
    }
    for (name, value) in extra {
        if !headers
            .iter()
            .any(|(sent, _)| sent.eq_ignore_ascii_case(name))
        {
            headers.push(((*name).to_string(), (*value).to_string()));
        }
    }
    Ok(headers)
}

pub fn clip(text: &str) -> String {
    sdk::cut(text, MAX_CHARS, ANSWER_HINT)
}

pub fn trimmed(text: &str) -> String {
    sdk::cut(&squeezed(text), ANSWER_CHARS, ANSWER_HINT)
}

fn squeezed(text: &str) -> String {
    if json::parse(text).is_err() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut escaped) = (false, false);
    for c in text.chars() {
        if quoted {
            out.push(c);
            (quoted, escaped) = match (escaped, c) {
                (true, _) => (true, false),
                (false, '\\') => (true, true),
                (false, '"') => (false, false),
                _ => (true, false),
            };
        } else if c == '"' {
            out.push(c);
            quoted = true;
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

pub fn answer(reply: &Reply) -> Result<String, String> {
    let text = trimmed(&reply.body);
    match reply.status {
        200..=299 if text.is_empty() => Ok("(empty answer)".to_string()),
        200..=299 => Ok(text),
        status => Err(format!("the service answered {status}:\n{text}")),
    }
}

#[cfg(test)]
mod tests {
    use crate::tools::connector::config::load;
    use crate::tools::connector::testing::{SIGNED, more, signed_by, signed_tools};
    use testkit::{Rig, Shelf, args};

    const CALL: &str = r#"{"service":"scanner","path":"/apps?page=0"}"#;

    #[test]
    fn a_signed_service_is_signed_by_the_plugin_that_knows_its_scheme_and_its_keys_never_show() {
        let rig = Rig::new().http_says(200, "{}");
        signed_tools()[0].run(&rig.ctx(), &args(CALL)).unwrap();
        let calls = rig.http.calls.lock().unwrap();
        let expected = "ECHO GET https://api.scanner.test/apps?page=0 id7:k3y 1700000000123 000102030405060708090a0b0c0d0e0f";
        assert!(
            calls[0]
                .1
                .contains(&("Authorization".into(), expected.into()))
        );
        let config = json::parse(SIGNED).unwrap();
        let services = load(&config, &more(), &Shelf::default()).unwrap();
        assert_eq!(format!("{:?}", services[0].signing), "Some(Signed(echo))");
    }

    #[test]
    fn a_scheme_no_plugin_offers_or_a_key_it_refuses_says_what_to_do() {
        let rig = Rig::new().http_says(200, "{}");
        let unsigned = signed_by(&more(), Vec::new())[0].run(&rig.ctx(), &args(CALL));
        let unsigned = unsigned.unwrap_err();
        assert!(
            unsigned.contains("echo scheme") && unsigned.contains("/plugins install"),
            "{unsigned}"
        );
        let env = more();
        env.set_var("SCAN_KEY", "bad");
        let refused = signed_by(
            &env,
            vec![std::sync::Arc::new(crate::tools::connector::testing::Echo)],
        )[0]
        .run(&rig.ctx(), &args(CALL))
        .unwrap_err();
        assert!(
            refused.contains("scanner could not sign the call: the key is not one"),
            "{refused}"
        );
        env.set_var("SCAN_KEY", "");
        let missing = load(&json::parse(SIGNED).unwrap(), &env, &Shelf::default()).unwrap();
        assert!(missing[0].headers.clone().unwrap_err().contains("SCAN_KEY"));
        assert!(rig.http.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn an_answer_loses_the_spaces_of_its_json_but_none_inside_its_strings() {
        use super::trimmed;
        let pretty = "{\n  \"key\": \"SIS-1\",\n  \"summary\": \"a \\\" b  c\",\n  \"id\": 12345678901234567890\n}";
        assert_eq!(
            trimmed(pretty),
            "{\"key\":\"SIS-1\",\"summary\":\"a \\\" b  c\",\"id\":12345678901234567890}"
        );
        assert_eq!(
            trimmed("not json:  kept   as is"),
            "not json:  kept   as is"
        );
    }

    #[test]
    fn a_long_answer_is_cut_and_says_how_to_ask_for_less() {
        use super::trimmed;
        let long = format!("[{}]", vec!["\"item\""; 3_000].join(", "));
        let cut = trimmed(&long);
        assert!(cut.chars().count() < 9_000);
        assert!(cut.contains("ask for fewer fields or a smaller page"));
    }
}
