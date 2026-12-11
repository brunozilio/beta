use super::catalog::{Preset, Signin};
use super::connect::{self, Secret};
use super::server::{self, addressed};
use super::{app_session, connecting, filled, handed, save, text};
use crate::app::App;
use crate::console::Step;
use crate::views::{browser, panel};
use builtin::tools::connector;
use builtin::tools::connector::kept::Values;
use json::Value;
use sdk::ports::Reply;
use sys::tr;
use sys::words::translate;

fn browser_label() -> &'static str {
    tr!("Through the browser: your own signed-in session")
}

fn token_label() -> &'static str {
    tr!("With a token: the REST API")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Signin,
    Browser,
    Token,
}

fn ways(preset: &Preset) -> Vec<(Way, String)> {
    let mut ways = Vec::new();
    if !matches!(preset.signin, Signin::None) {
        ways.push((Way::Signin, translate(&preset.signin_label)));
    }
    if !preset.browser.is_empty() {
        ways.push((Way::Browser, browser_label().to_string()));
    }
    let token = match preset.token_label.as_str() {
        "" => token_label().to_string(),
        label => translate(label),
    };
    ways.push((Way::Token, token));
    ways
}

struct Plan {
    steps: Vec<Step>,
    how: Option<usize>,
    place: Option<usize>,
    address: Option<usize>,
    asks: usize,
}

pub fn steps(app: &mut App, preset: &Preset, given: &str) -> Result<(), String> {
    if !app.interactive {
        return connect::connect(app, &preset.name, (given, ""), Secret::Open);
    }
    let plan = plan(preset, given);
    let Some(answers) = filled(app, &plan.steps)? else {
        return Ok(());
    };
    let picked = |at: Option<usize>| at.and_then(|at| answers.get(at)).map_or("", String::as_str);
    let way = ways(preset)
        .into_iter()
        .find(|(_, label)| label == picked(plan.how));
    let url = url(preset, given, picked(plan.place), picked(plan.address));
    match way.map_or(Way::Token, |(way, _)| way) {
        Way::Browser => return through_browser(app, preset),
        Way::Signin => return signed(app, preset, &url),
        Way::Token => {}
    }
    let typed = answers.iter().skip(plan.asks);
    let values = preset
        .asks
        .iter()
        .zip(typed)
        .map(|(ask, typed)| (ask.key.to_string(), typed.trim().to_string()))
        .collect();
    connecting(app, &preset.label, |app| reach(app, preset, &url, values))
}

fn plan(preset: &Preset, given: &str) -> Plan {
    let mut steps = Vec::new();
    let ways = ways(preset);
    let labels: Vec<&str> = ways.iter().map(|(_, label)| label.as_str()).collect();
    let how = (ways.len() > 1 && given.is_empty()).then(|| {
        let title = tr!("How to connect {}", preset.label);
        steps.push(step(tr!("How"), &title, &labels, None));
        0
    });
    let token = how.and_then(|at| {
        let token = ways.iter().find(|(way, _)| *way == Way::Token);
        token.map(|(_, label)| (at, label.clone()))
    });
    let somewhere = token.clone().filter(|_| !preset.browser.is_empty());
    let (mut place, mut address) = (None, None);
    if given.is_empty() && !preset.places.is_empty() {
        let labels: Vec<&str> = preset
            .places
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        let title = tr!("Where your {} runs", preset.label);
        place = Some(steps.len());
        steps.push(step(tr!("Where"), &title, &labels, somewhere));
        if let Some((label, _)) = preset.places.iter().find(|(_, url)| url.is_empty()) {
            address = Some(steps.len());
            let needs = Some((steps.len() - 1, label.clone()));
            steps.push(step(tr!("Address"), &address_title(preset), &[], needs));
        }
    } else if given.is_empty() && preset.url.is_empty() {
        address = Some(steps.len());
        steps.push(step(
            tr!("Address"),
            &address_title(preset),
            &[],
            token.clone(),
        ));
    }
    let asks = steps.len();
    steps.extend(preset.asks.iter().map(|ask| Step {
        secret: ask.secret,
        ..step(
            &translate(&ask.header),
            &translate(&ask.title),
            &[],
            token.clone(),
        )
    }));
    Plan {
        steps,
        how,
        place,
        address,
        asks,
    }
}

fn step(header: &str, title: &str, choices: &[&str], needs: Option<(usize, String)>) -> Step {
    Step {
        header: header.to_string(),
        title: title.to_string(),
        choices: choices.iter().map(|choice| choice.to_string()).collect(),
        needs,
        ..Step::default()
    }
}

fn url(preset: &Preset, given: &str, place: &str, address: &str) -> String {
    if !given.is_empty() {
        return given.to_string();
    }
    let fixed = preset
        .places
        .iter()
        .find(|(label, _)| label == place)
        .map(|(_, url)| url.as_str())
        .filter(|url| !url.is_empty());
    match (fixed, address) {
        (Some(url), _) => url.to_string(),
        (None, "") => preset.url.to_string(),
        (None, typed) => typed.trim().to_string(),
    }
}

fn reach(app: &mut App, preset: &Preset, url: &str, values: Values) -> Result<(), String> {
    let site = addressed(url.trim());
    let mut tried = gateway(app, preset, &site).into_iter().collect::<Vec<_>>();
    tried.push(site.clone());
    let mut failed = String::new();
    for url in tried {
        let secret = Secret::Kept(values.clone());
        match connect::connect(app, &preset.name, (&url, ""), secret) {
            Ok(()) => return Ok(()),
            Err(why) => failed = why,
        }
    }
    let secret = Secret::Kept(values);
    let accepts = |url: &str| connect::accepted(app, &preset.name, url, &secret);
    let Some((place, url)) = elsewhere(preset, &site, accepts) else {
        return Err(failed);
    };
    connect::connected(app, &preset.name, (url, ""), secret)?;
    app.console.brief(&moved(preset, place, &site))
}

fn elsewhere<'p>(
    preset: &'p Preset,
    site: &str,
    accepts: impl Fn(&str) -> bool,
) -> Option<(&'p str, &'p str)> {
    preset
        .places
        .iter()
        .map(|(label, url)| (label.as_str(), url.as_str()))
        .filter(|(_, url)| !url.is_empty() && addressed(url) != site)
        .find(|(_, url)| accepts(url))
}

fn moved(preset: &Preset, place: &str, site: &str) -> String {
    let picked = preset.places.iter().find(|(_, url)| addressed(url) == site);
    let picked = picked.map_or(site, |(label, _)| label.as_str());
    tr!(
        "Connected {} at {}: the credentials belong there, not to {}.",
        preset.label,
        place,
        picked
    )
}

fn gateway(app: &App, preset: &Preset, site: &str) -> Option<String> {
    if preset.gateway.is_empty() {
        return None;
    }
    let url = format!("{}/_edge/tenant_info", site.trim_end_matches('/'));
    let accept = [("Accept".to_string(), "application/json".to_string())];
    let reply = app.host.http.get(&url, &accept).ok()?;
    cloud(&reply).map(|id| format!("{}/{id}", preset.gateway))
}

fn cloud(reply: &Reply) -> Option<String> {
    let answer = json::parse(&reply.body)
        .ok()
        .filter(|_| reply.status == 200)?;
    let id = answer.get("cloudId")?.as_str()?;
    let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
    let valid = !id.is_empty() && id.chars().all(plain);
    valid.then(|| id.to_string())
}

pub fn address_title(preset: &Preset) -> String {
    tr!(
        "Address of your {}, such as {}",
        preset.label,
        preset.example
    )
}

fn signed(app: &mut App, preset: &Preset, place: &str) -> Result<(), String> {
    match &preset.signin {
        Signin::Handed(handed) => handed::signed(app, preset, handed, &addressed(place)),
        Signin::Session(session) => app_session::signed(app, preset, session),
        _ => server::signed(app, &preset.name, signs_in_at(preset, place)?),
    }
}

fn signs_in_at<'p>(preset: &'p Preset, place: &str) -> Result<&'p str, String> {
    let Signin::Mcp(servers) = &preset.signin else {
        return Err(tr!("{} has no sign-in on the browser", preset.label));
    };
    let place = addressed(place);
    let found = servers.iter().find(|(api, _)| addressed(api) == place);
    let found = found.map(|(_, url)| url.as_str());
    found.ok_or_else(|| tr!("{} has no sign-in for {}", preset.label, place))
}

fn through_browser(app: &mut App, preset: &Preset) -> Result<(), String> {
    if !browser::ready(app)? {
        return Ok(());
    }
    let fields = [
        ("name", preset.name.as_str()),
        ("kind", "browser"),
        ("url", &preset.site),
        ("about", &preset.browser),
    ];
    let owned = |(key, value): &(&str, &str)| ((*key).to_string(), text(value));
    let entry = Value::Object(fields.iter().map(owned).collect());
    let service = connector::service(&entry, app.host.env)?;
    save(app, entry, service)?;
    let title = tr!("Connected {} through the browser", preset.label);
    match restart(&preset.label, app.extension.offered()) {
        None => app.console.brief(&format!("{title}.")),
        Some(note) => panel::show(app, &title, &[&note]),
    }
}

fn restart(label: &str, offered: bool) -> Option<String> {
    (!offered).then(|| {
        tr!(
            "The browser tools load when {} starts: start it again before asking the agent to open {}.",
            sys::brand::name(),
            label
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::catalog::testing::find;
    use super::{browser_label, cloud, elsewhere, moved, plan, restart, signs_in_at, token_label};
    use sdk::ports::Reply;
    use std::cell::RefCell;

    fn reply(status: u16, body: &str) -> Reply {
        Reply {
            status,
            body: body.to_string(),
        }
    }

    #[test]
    fn only_a_plain_cloud_id_from_a_found_site_leads_to_the_gateway() {
        let found = reply(200, r#"{"cloudId":"a1b2-c3d4"}"#);
        assert_eq!(cloud(&found).as_deref(), Some("a1b2-c3d4"));
        assert_eq!(cloud(&reply(404, r#"{"cloudId":"a1"}"#)), None);
        assert_eq!(cloud(&reply(200, r#"{"cloudId":"../admin"}"#)), None);
        assert_eq!(cloud(&reply(200, r#"{"cloudId":""}"#)), None);
        assert_eq!(cloud(&reply(200, "<html>")), None);
    }

    #[test]
    fn a_restart_is_asked_only_when_the_browser_tools_did_not_load_at_start() {
        assert_eq!(restart("Figma", true), None);
        let note = restart("Figma", false).unwrap_or_default();
        assert!(
            note.contains("start it again") && note.contains("Figma"),
            "{note}"
        );
    }

    #[test]
    fn a_refused_place_hands_the_credentials_to_the_other_fixed_places_in_order() {
        let datadog = find("datadog").unwrap();
        let asked = RefCell::new(Vec::new());
        let found = elsewhere(&datadog, "https://api.datadoghq.com", |url| {
            asked.borrow_mut().push(url.to_string());
            url == "https://api.us5.datadoghq.com"
        });
        assert_eq!(
            found.map(|(_, url)| url),
            Some("https://api.us5.datadoghq.com")
        );
        assert_eq!(
            asked.into_inner(),
            [
                "https://api.us3.datadoghq.com",
                "https://api.us5.datadoghq.com"
            ]
        );
        assert_eq!(
            elsewhere(&datadog, "https://api.datadoghq.com", |_| false),
            None
        );
        let sonar = find("sonarqube").unwrap();
        let tried = RefCell::new(Vec::new());
        elsewhere(&sonar, "https://sonarcloud.io", |url| {
            tried.borrow_mut().push(url.to_string());
            false
        });
        assert_eq!(tried.into_inner(), ["https://sonarqube.us"]);
    }

    #[test]
    fn connecting_at_another_place_names_both_places() {
        let datadog = find("datadog").unwrap();
        let said = moved(
            &datadog,
            "Datadog US5, us5.datadoghq.com",
            "https://api.datadoghq.com",
        );
        assert_eq!(
            said,
            "Connected Datadog at Datadog US5, us5.datadoghq.com: the credentials belong there, not to Datadog US1, app.datadoghq.com."
        );
    }

    fn shown(preset: &str) -> Vec<(String, Vec<String>, bool)> {
        let plan = plan(&find(preset).unwrap(), "");
        let each = plan.steps.into_iter();
        each.map(|step| (step.header, step.choices, step.needs.is_some()))
            .collect()
    }

    #[test]
    fn datadog_offers_the_sign_in_first_asks_the_site_for_both_ways_and_keys_only_for_the_service_account()
     {
        let datadog = find("datadog").unwrap();
        let steps = shown("datadog");
        let headers: Vec<&str> = steps.iter().map(|(header, _, _)| header.as_str()).collect();
        assert_eq!(headers, ["How", "Where", "API key", "App key"]);
        assert_eq!(
            steps[0].1,
            [datadog.signin_label.clone(), datadog.token_label.clone()]
        );
        assert!(!steps[1].2 && steps[2].2 && steps[3].2);
        let us5 = signs_in_at(&datadog, "https://api.us5.datadoghq.com");
        assert_eq!(us5, Ok("https://mcp.us5.datadoghq.com/v1/mcp"));
        assert!(signs_in_at(&datadog, "https://elsewhere.test").is_err());
        assert!(signs_in_at(&find("jira").unwrap(), "https://jira.test").is_err());
    }

    #[test]
    fn figma_keeps_the_browser_and_the_token_and_jira_asks_no_way() {
        let figma = find("figma").unwrap();
        assert_eq!(
            shown("figma")[0].1,
            [
                figma.signin_label.clone(),
                browser_label().to_string(),
                figma.token_label.clone()
            ]
        );
        assert!(!token_label().is_empty());
        assert!(shown("jira").iter().all(|(header, _, _)| header != "How"));
    }
}
