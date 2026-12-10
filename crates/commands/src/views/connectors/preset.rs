use super::catalog::Preset;
use super::listing::choose;
use super::{connect, save, text, variable};
use crate::app::App;
use crate::slash::BACK;
use crate::views::browser;
use builtin::tools::connector;
use builtin::tools::connector::grant::Grant;
use json::Value;

pub fn steps(app: &mut App, preset: &Preset) -> Result<(), String> {
    if !preset.browser.is_empty() {
        let ways = [
            "Through the browser: your own signed-in session",
            "With a token: the REST API",
            BACK,
        ];
        let title = format!("How to reach {}", preset.label);
        let picked = app.console.choose(&title, &[], &ways)?;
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
        let picked = app.console.choose(&title, &[], &labels)?;
        if picked == Some(preset.places.len()) {
            return choose(app);
        }
        match picked.and_then(|at| preset.places.get(at)) {
            Some((_, "")) => match app.console.text(&address_title(preset))? {
                Some(typed) => url = typed,
                None => return Ok(()),
            },
            Some((_, fixed)) => url = (*fixed).to_string(),
            None if app.interactive => return Ok(()),
            None => {}
        }
    }
    let typed = match typable(app, preset) {
        true => app.console.secret(&format!(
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

fn typable(app: &App, preset: &Preset) -> bool {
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

fn through_browser(app: &mut App, preset: &Preset) -> Result<(), String> {
    if !browser::ready(app)? {
        return app.console.notice(&format!(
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
    save(app, entry, service)?;
    app.console.notice(&format!(
        "Connected {} through the browser. The agent opens its links in your signed-in session; if the extension was installed just now, start beta again so the browser tools load.",
        preset.label
    ))
}
