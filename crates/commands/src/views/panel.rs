use crate::app::App;
use crate::slash::BACK;

const DISCONNECT: &str = "Disconnect";

pub fn disconnect(app: &App, title: &str, fields: &[(&str, String)]) -> Result<bool, String> {
    let picked = app.console.fields(title, fields, &[DISCONNECT, BACK])?;
    Ok(picked == Some(0))
}
