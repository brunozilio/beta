use crate::app::App;
use crate::commands::{BACK, CONNECTED};
use crate::screen::panel;
use crate::screen::{Signing, lock, signing};
use std::io::Write;

pub fn handle<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => choose(app),
        [id, "off"] => turn_off(app, id),
        _ => sign_in(app, args),
    }
}

fn mark(each: &harness::Listed) -> &'static str {
    if each.connected { CONNECTED } else { "" }
}

fn listed(providers: &[harness::Listed]) -> String {
    let line = |each: &harness::Listed| {
        format!("{:<12} {} {}", each.info.id, each.info.label, mark(each))
            .trim_end()
            .to_string()
    };
    let lines: Vec<String> = providers.iter().map(line).collect();
    format!(
        "{}\nConnect one with /connect <provider>.",
        lines.join("\n")
    )
}

fn choose<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    loop {
        let providers = app.session.providers();
        let names: Vec<String> = providers
            .iter()
            .map(|each| format!("{} {}", each.info.label, mark(each)))
            .collect();
        let mut labels: Vec<&str> = names.iter().map(|name| name.trim_end()).collect();
        labels.push(BACK);
        let picked = lock(&app.ui).pick("Connect a provider", &labels, Vec::new())?;
        let Some(found) = picked.and_then(|at| providers.get(at)) else {
            return match app.interactive {
                true => Ok(()),
                false => app.screen.notice(&listed(&providers)),
            };
        };
        let id = found.info.id;
        if !found.connected {
            match signed_in(app, id)? {
                true => return Ok(()),
                false => continue,
            }
        }
        let fields = [
            ("Status", format!("{CONNECTED} connected")),
            ("Provider", id.to_string()),
        ];
        if panel::disconnect(app, found.info.label, &fields)? {
            disconnect(app, id)?;
        }
    }
}

pub fn sign_in<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    signed_in(app, args).map(|_| ())
}

fn signed_in<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<bool, String> {
    let (id, key) = args.split_once(' ').unwrap_or((args, ""));
    let variable = variable(id);
    let key = match key {
        "" => std::env::var(&variable).unwrap_or_default(),
        "key" => typed_key(app, id, &variable)?,
        _ => {
            return Err(format!(
                "a key typed here stays on the screen; use /connect {id} key and type it in the hidden field, or set {variable}"
            ));
        }
    };
    let fields = [("key".to_string(), key)];
    let on = Signing {
        ui: &app.ui,
        screen: app.screen,
        callback: app.host.callback,
        interactive: app.interactive,
    };
    let providers = app.session.providers();
    let named = providers.iter().find(|each| each.info.id == id);
    let title = format!("Connect {}", named.map_or(id, |each| each.info.label));
    let session = &mut app.session;
    let connected = signing(&on, &title, || session.connect(id, &fields));
    app.screen.withdraw()?;
    let connected = connected.map_err(|error| {
        format!("{error} (an API key can also come from the {variable} variable)")
    })?;
    if connected.is_none() {
        app.screen.brief("Sign-in cancelled.")?;
        return Ok(false);
    }
    refresh(app);
    app.screen
        .brief(&format!("Connected {id}. Choose a model with /model."))?;
    Ok(true)
}

fn turn_off<W: Write + Send>(app: &mut App<W>, id: &str) -> Result<(), String> {
    let providers = app.session.providers();
    let connected = providers
        .iter()
        .any(|each| each.connected && each.info.id == id);
    if !connected {
        return Err(format!(
            "{id} is not connected; /connect lists the providers"
        ));
    }
    disconnect(app, id)
}

fn disconnect<W: Write + Send>(app: &mut App<W>, id: &str) -> Result<(), String> {
    app.session.disconnect(id)?;
    refresh(app);
    app.screen.brief(&format!("Disconnected {id}."))
}

fn refresh<W: Write + Send>(app: &mut App<W>) {
    let (models, _) = app.session.models();
    let ids: Vec<String> = models.into_iter().map(|model| model.id).collect();
    app.menus(&ids);
}

fn variable(id: &str) -> String {
    let upper = |letter: char| match letter.is_ascii_alphanumeric() {
        true => letter.to_ascii_uppercase(),
        false => '_',
    };
    let name: String = id.chars().map(upper).collect();
    format!("{name}_API_KEY")
}

fn typed_key<W: Write + Send>(app: &App<W>, id: &str, variable: &str) -> Result<String, String> {
    let typed = lock(&app.ui).secret(&format!("API key for {id}"))?;
    typed.ok_or_else(|| format!("no key was given; type one or set {variable}"))
}
