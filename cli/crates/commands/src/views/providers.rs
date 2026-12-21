use crate::app::App;
use crate::slash::{CONNECTED, back};
use crate::views::addressed::{self, Asked};
use crate::views::panel;
use sdk::Access;
use words::tr;

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    match args.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => choose(app),
        [id, "off"] => turn_off(app, id),
        _ => sign_in(app, args),
    }
}

fn mark(each: &builtin::signin::Listed) -> &'static str {
    if each.connected { CONNECTED } else { "" }
}

fn listed(providers: &[builtin::signin::Listed]) -> String {
    let line = |each: &builtin::signin::Listed| {
        format!("{:<12} {} {}", each.info.id, each.info.label, mark(each))
            .trim_end()
            .to_string()
    };
    let lines: Vec<String> = providers.iter().map(line).collect();
    format!(
        "{}\n{}",
        lines.join("\n"),
        tr!("Connect one with /provider <provider>.")
    )
}

fn choose(app: &mut App) -> Result<(), String> {
    loop {
        let providers = app.signins.listed();
        let names: Vec<String> = providers
            .iter()
            .map(|each| format!("{} {}", each.info.label, mark(each)))
            .collect();
        let mut labels: Vec<&str> = names.iter().map(|name| name.trim_end()).collect();
        labels.push(back());
        let picked = app.console.pick(tr!("Connect a provider"), &labels)?;
        let Some(found) = picked.and_then(|at| providers.get(at)) else {
            return match app.interactive {
                true => Ok(()),
                false => app.console.notice(&listed(&providers)),
            };
        };
        let id = found.info.id;
        if !found.connected {
            match signed_in(app, id, true)? {
                true => return Ok(()),
                false => continue,
            }
        }
        let fields = [
            (tr!("Status"), format!("{CONNECTED} {}", tr!("connected"))),
            (tr!("Provider"), id.to_string()),
        ];
        if panel::disconnect(app, found.info.label, &fields)? {
            disconnect(app, id)?;
        }
    }
}

pub fn sign_in(app: &mut App, args: &str) -> Result<(), String> {
    signed_in(app, args, false).map(|_| ())
}

fn signed_in(app: &mut App, args: &str, back: bool) -> Result<bool, String> {
    let (id, key) = args.split_once(' ').unwrap_or((args, ""));
    let variable = variable(id);
    let providers = app.signins.listed();
    let named = providers.iter().find(|each| each.info.id == id);
    let keyed = named.is_some_and(|each| each.info.access == Access::Key);
    let fills = addressed::suggested(app, id);
    if keyed && !fills.is_empty() {
        let label = named.map_or(id, |each| each.info.label);
        let asked = Asked {
            id,
            label,
            variable: &variable,
            back,
        };
        return addressed::connect(app, &asked, key.trim(), &fills);
    }
    let key = match key {
        "" => match app.host.env.var(&variable) {
            Some(found) if !found.is_empty() => found,
            _ if keyed => typed_key(app, id, &variable)?,
            _ => String::new(),
        },
        "key" => typed_key(app, id, &variable)?,
        _ => return Err(typed_refusal(id, &variable)),
    };
    let fields = [("key".to_string(), key)];
    let title = tr!("Connect {}", named.map_or(id, |each| each.info.label));
    let (console, callback, host, plugins) =
        (app.console, app.host.lent.callback, app.host, app.plugins);
    let (session, signins) = (&mut app.session, &app.signins);
    let mut connected = None;
    let finished = console.signing(&title, callback, &mut || {
        connected = Some(crate::signing::connect(
            (session, signins, host, plugins),
            id,
            &fields,
        ));
    });
    console.withdraw()?;
    let connected = match (finished?, connected) {
        (true, Some(connected)) => Some(connected),
        _ => None,
    };
    let connected = connected.transpose().map_err(|error| {
        tr!(
            "{} (an API key can also come from the {} variable)",
            error,
            variable
        )
    })?;
    if connected.is_none() {
        app.console.brief(tr!("Sign-in cancelled."))?;
        return Ok(false);
    }
    announce(app, id)?;
    Ok(true)
}

pub(super) fn announce(app: &mut App, id: &str) -> Result<(), String> {
    refresh(app);
    app.console
        .brief(&tr!("Connected {}. Choose a model with /model.", id))
}

pub(super) fn typed_refusal(id: &str, variable: &str) -> String {
    tr!(
        "a key typed here stays on the screen; use /provider {} key and type it in the hidden field, or set {}",
        id,
        variable
    )
}

fn turn_off(app: &mut App, id: &str) -> Result<(), String> {
    let providers = app.signins.listed();
    let connected = providers
        .iter()
        .any(|each| each.connected && each.info.id == id);
    if !connected {
        return Err(tr!(
            "{} is not connected; /provider lists the providers",
            id
        ));
    }
    disconnect(app, id)
}

fn disconnect(app: &mut App, id: &str) -> Result<(), String> {
    crate::signing::disconnect(&mut app.session, &app.signins, id)?;
    refresh(app);
    app.console.brief(&tr!("Disconnected {}.", id))
}

fn refresh(app: &mut App) {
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

fn typed_key(app: &App, id: &str, variable: &str) -> Result<String, String> {
    let typed = app.console.secret(&tr!("API key for {}", id))?;
    typed.ok_or_else(|| tr!("no key was given; type one or set {}", variable))
}
