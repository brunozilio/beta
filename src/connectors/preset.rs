use super::listing::choose;
use super::{connect, others, text, variable};
use crate::app::App;
use crate::browsing;
use crate::catalog::Preset;
use crate::commands::BACK;
use crate::screen::lock;
use builtin::tools::connector;
use builtin::tools::grant::Grant;
use json::Value;
use std::io::Write;

pub fn steps<W: Write + Send>(app: &mut App<W>, preset: &Preset) -> Result<(), String> {
    if !preset.browser.is_empty() {
        let ways = [
            "Through the browser: your own signed-in session",
            "With a token: the REST API",
            BACK,
        ];
        let title = format!("How to reach {}", preset.label);
        let picked = lock(&app.ui).choose(&title, &[], &ways)?;
        match picked {
            Some(0) => return through_browser(app, preset),
            Some(1) => {}
            Some(_) => return choose(app),
            None if app.interactive => return Ok(()),
            None => {}
        }
    }
    let mut url = String::new();
    if !preset.places.is_empty() {
        let mut labels: Vec<&str> = preset.places.iter().map(|(label, _)| *label).collect();
        labels.push(BACK);
        let title = format!("Where your {} runs", preset.label);
        let picked = lock(&app.ui).choose(&title, &[], &labels)?;
        if picked == Some(preset.places.len()) {
            return choose(app);
        }
        match picked.and_then(|at| preset.places.get(at)) {
            Some((_, "")) => match lock(&app.ui).text(&address_title(preset))? {
                Some(typed) => url = typed,
                None => return Ok(()),
            },
            Some((_, fixed)) => url = (*fixed).to_string(),
            None if app.interactive => return Ok(()),
            None => {}
        }
    }
    let typed = match typable(app, preset) {
        true => lock(&app.ui).secret(&format!(
            "{} token; it stays hidden (setting {} works too)",
            preset.label, preset.token
        ))?,
        false => None,
    };
    let grant = typed.map(|access| Grant {
        access,
        ..Grant::default()
    });
    connect::connect(app, preset.name, (&url, ""), grant)
}

fn typable<W: Write + Send>(app: &App<W>, preset: &Preset) -> bool {
    let from_variable = |(_, value): &(&str, &str)| value.starts_with('$');
    app.interactive
        && preset.user.is_empty()
        && preset.scheme.is_empty()
        && !preset.headers.iter().any(from_variable)
        && variable(preset.token).is_none()
}

pub fn address_title(preset: &Preset) -> String {
    format!(
        "Address of your {}, such as {}",
        preset.label, preset.example
    )
}

fn through_browser<W: Write + Send>(app: &mut App<W>, preset: &Preset) -> Result<(), String> {
    if !browsing::ready(app)? {
        return app.screen.notice(&format!(
            "{} through the browser needs the browser extension connected; run /connector again once it is.",
            preset.label
        ));
    }
    let fields = [
        ("name", preset.name),
        ("kind", "browser"),
        ("url", preset.site),
        ("about", preset.browser),
    ];
    let owned = |(key, value): &(&str, &str)| ((*key).to_string(), text(value));
    let entry = Value::Object(fields.iter().map(owned).collect());
    let service = connector::service(&entry, &|_| None)?;
    let mut saved = others(app, preset.name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.borrow_mut();
    services.retain(|each| each.name != preset.name);
    services.push(service);
    drop(services);
    app.screen.notice(&format!(
        "Connected {} through the browser. The agent opens its links in your signed-in session; if the extension was installed just now, start beta again so the browser tools load.",
        preset.label
    ))
}
