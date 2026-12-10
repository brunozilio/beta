use super::catalog::Preset;
use super::connect::{self, Secret};
use super::listing::choose;
use super::server::addressed;
use super::{save, text};
use crate::app::App;
use crate::slash::BACK;
use crate::views::{browser, panel};
use builtin::tools::connector;
use builtin::tools::connector::kept::Values;
use json::Value;
use sdk::ports::Reply;

const WAYS: [&str; 3] = [
    "Through the browser: your own signed-in session",
    "With a token: the REST API",
    BACK,
];

enum Place {
    At(String),
    Back,
    Left,
}

pub fn steps(app: &mut App, preset: &Preset, given: &str) -> Result<(), String> {
    if !app.interactive {
        return connect::connect(app, preset.name, (given, ""), Secret::Open);
    }
    if !preset.browser.is_empty() && given.is_empty() {
        let title = format!("How to reach {}", preset.label);
        match app.console.choose(&title, &[], &WAYS)? {
            Some(0) => return through_browser(app, preset),
            Some(1) => {}
            Some(_) => return choose(app),
            None => return Ok(()),
        }
    }
    let place = match given {
        "" => place(app, preset)?,
        given => Place::At(given.to_string()),
    };
    let url = match place {
        Place::At(url) => url,
        Place::Back => return choose(app),
        Place::Left => return Ok(()),
    };
    match asked(app, preset)? {
        Some(values) => reach(app, preset, &url, values),
        None => Ok(()),
    }
}

fn typed(app: &App, preset: &Preset) -> Result<Place, String> {
    let typed = app.console.text(&address_title(preset))?;
    Ok(typed.map_or(Place::Left, Place::At))
}

fn place(app: &App, preset: &Preset) -> Result<Place, String> {
    if preset.places.is_empty() && preset.url.is_empty() {
        return typed(app, preset);
    }
    if preset.places.is_empty() {
        return Ok(Place::At(preset.url.to_string()));
    }
    let mut labels: Vec<&str> = preset.places.iter().map(|(label, _)| *label).collect();
    labels.push(BACK);
    let title = format!("Where your {} runs", preset.label);
    let Some(at) = app.console.choose(&title, &[], &labels)? else {
        return Ok(Place::Left);
    };
    match preset.places.get(at) {
        None => Ok(Place::Back),
        Some((_, "")) => typed(app, preset),
        Some((_, fixed)) => Ok(Place::At((*fixed).to_string())),
    }
}

fn asked(app: &App, preset: &Preset) -> Result<Option<Values>, String> {
    let mut values = Vec::new();
    for ask in preset.asks {
        let typed = match ask.secret {
            true => app.console.secret(ask.title)?,
            false => app.console.text(ask.title)?,
        };
        let Some(typed) = typed else {
            return Ok(None);
        };
        values.push((ask.key.to_string(), typed.trim().to_string()));
    }
    Ok(Some(values))
}

fn reach(app: &mut App, preset: &Preset, url: &str, values: Values) -> Result<(), String> {
    let site = addressed(url.trim());
    let mut tried = gateway(app, preset, &site).into_iter().collect::<Vec<_>>();
    tried.push(site);
    let mut failed = String::new();
    for url in tried {
        let secret = Secret::Kept(values.clone());
        match connect::connect(app, preset.name, (&url, ""), secret) {
            Ok(()) => return Ok(()),
            Err(why) => failed = why,
        }
    }
    Err(failed)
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
    format!(
        "Address of your {}, such as {}",
        preset.label, preset.example
    )
}

fn through_browser(app: &mut App, preset: &Preset) -> Result<(), String> {
    if !browser::ready(app)? {
        return Ok(());
    }
    let fields = [
        ("name", preset.name),
        ("kind", "browser"),
        ("url", preset.site),
        ("about", preset.browser),
    ];
    let owned = |(key, value): &(&str, &str)| ((*key).to_string(), text(value));
    let entry = Value::Object(fields.iter().map(owned).collect());
    let service = connector::service(&entry, app.host.env)?;
    save(app, entry, service)?;
    let title = format!("Connected {} through the browser", preset.label);
    panel::show(
        app,
        &title,
        &[
            "The agent opens its links in your signed-in session.",
            "If the extension was installed just now, start beta again so the browser tools load.",
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::cloud;
    use sdk::ports::Reply;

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
}
