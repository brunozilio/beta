use super::{Kind, Service, Shared};
use crate::tools::connector::grant;
use sdk::ToolCtx;

pub fn listing(services: &[Service]) -> String {
    if services.is_empty() {
        return "No service is connected. The person connects one with /connector.".to_string();
    }
    let line = |each: &Service| format!("- {} ({}): {}", each.name, each.kind.label(), each.about);
    let lines: Vec<String> = services.iter().map(line).collect();
    format!("The connected services are:\n{}", lines.join("\n"))
}

pub fn found(services: &Shared, name: &str, kind: Kind) -> Result<Service, String> {
    let services = services.borrow();
    let known = services.iter().find(|each| each.name == name);
    let service =
        known.ok_or_else(|| format!("there is no service named {name}. {}", listing(&services)))?;
    let other = match service.kind {
        Kind::Mcp => {
            "it is an MCP server: list its tools with connector_get and use connector_call"
        }
        Kind::Rest => "it is a REST service: use connector_get and connector_post with a path",
        Kind::Browser => {
            "it is reached through the browser: load the browser_tools skill and open its links there"
        }
    };
    match service.kind == kind {
        true => Ok(service.clone()),
        false => Err(format!("{name} does not take this call; {other}")),
    }
}

pub fn current(
    ctx: &ToolCtx,
    services: &Shared,
    name: &str,
    kind: Kind,
) -> Result<Service, String> {
    let mut service = found(services, name, kind)?;
    let now = ctx.clock.now_ms();
    let Some(held) = service.grant.clone().filter(|held| grant::stale(held, now)) else {
        return Ok(service);
    };
    let fresh = grant::renewed(ctx.http, &held, now).map_err(|why| {
        format!("the sign-in of {name} ended ({why}); the person connects it again with /connector")
    })?;
    grant::keep(ctx.files, &service.store, name, Some(&fresh))?;
    service.grant = Some(fresh);
    let mut all = services.borrow_mut();
    if let Some(kept) = all.iter_mut().find(|each| each.name == name) {
        *kept = service.clone();
    }
    Ok(service)
}
#[cfg(test)]
mod tests {
    use crate::tools::connector::grant::{self, Grant};
    use crate::tools::connector::testing::{CONFIG, READY, get, loaded, variable};
    use crate::tools::connector::{config::load, tools};
    use std::cell::RefCell;
    use std::rc::Rc;
    use testkit::{Rig, args};

    #[test]
    fn with_no_connector_the_tools_say_how_to_connect_one_and_see_one_added_later() {
        let rig = Rig::new();
        let none = load(&rig.files, "/home/config.json", &variable).unwrap();
        assert!(none.is_empty() && loaded(r#"{"model":"m"}"#).unwrap().is_empty());
        let shared = Rc::new(RefCell::new(none));
        let tools = tools(&shared);
        assert!(
            tools[0]
                .run(&rig.ctx(), &args("{}"))
                .unwrap()
                .contains("/connector")
        );
        shared.borrow_mut().extend(loaded(CONFIG).unwrap());
        assert!(
            tools[0]
                .run(&rig.ctx(), &args("{}"))
                .unwrap()
                .contains("- jira (REST)")
        );
    }

    #[test]
    fn no_arguments_lists_the_services_and_an_unknown_one_says_which_exist() {
        let rig = Rig::new();
        let listed = get(&rig, "{}").unwrap();
        assert!(listed.contains("- jira (REST): The tracker."));
        assert!(listed.contains("- atlas (MCP): Jira by MCP."));
        let unknown = get(&rig, r#"{"service":"nope","path":"/x"}"#).unwrap_err();
        assert!(unknown.contains("no service named nope") && unknown.contains("- figma"));
    }

    #[test]
    fn a_signed_in_service_sends_its_token_renews_it_when_it_ends_and_keeps_the_new_one() {
        let config = r#"{"connectors":[{"name":"docs","kind":"mcp","url":"https://mcp.test/mcp","auth":"grant"}]}"#;
        let rig = Rig::new().with_file("/home/config.json", config);
        let missing = load(&rig.files, "/home/config.json", &variable).unwrap();
        let tools_without = tools(&Rc::new(RefCell::new(missing)));
        let list = args(r#"{"service":"docs"}"#);
        let error = tools_without[0].run(&rig.ctx(), &list).unwrap_err();
        assert!(error.contains("/connector") && rig.http.calls.lock().unwrap().is_empty());
        let held = Grant {
            access: "old".to_string(),
            refresh: "again".to_string(),
            expires_ms: 1,
            token_url: "https://as.test/token".to_string(),
            client_id: "c1".to_string(),
            client_secret: String::new(),
        };
        grant::keep(&rig.files, "/home/grants.json", "docs", Some(&held)).unwrap();
        let rig = rig
            .http_says(200, r#"{"access_token":"new","expires_in":3600}"#)
            .http_says(200, READY)
            .http_says(202, "")
            .http_says(200, r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#);
        let services = load(&rig.files, "/home/config.json", &variable).unwrap();
        tools(&Rc::new(RefCell::new(services)))[0]
            .run(&rig.ctx(), &list)
            .unwrap();
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls[0].0, "https://as.test/token");
        assert!(
            calls[1]
                .1
                .contains(&("Authorization".into(), "Bearer new".into()))
        );
        let kept = grant::of(&rig.files, "/home/grants.json", "docs")
            .unwrap()
            .unwrap();
        assert_eq!(kept.access, "new");
    }
}
