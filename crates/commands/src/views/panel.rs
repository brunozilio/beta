use crate::app::App;
use crate::slash::back;

const DISCONNECT: &str = "Disconnect";

pub fn show(app: &App, title: &str, body: &[&str]) -> Result<(), String> {
    if !app.interactive {
        return app.console.notice(&body.join("\n"));
    }
    app.console.choose(title, body, &[back()]).map(drop)
}

pub fn disconnect(app: &App, title: &str, fields: &[(&str, String)]) -> Result<bool, String> {
    let picked = app.console.fields(title, fields, &[DISCONNECT, back()])?;
    Ok(picked == Some(0))
}
