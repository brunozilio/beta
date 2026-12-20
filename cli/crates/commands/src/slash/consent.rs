use crate::app::App;
use words::tr;

pub(super) fn bound<'a>(name: &str, args: &'a str) -> Option<(&'a str, &'a str)> {
    if name != "tools" {
        return None;
    }
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        ["add", named, variable] if !variable.contains(['.', ':']) => Some((*named, *variable)),
        ["add", _, url, variable] if *variable != "oauth" => Some((*url, *variable)),
        _ => None,
    }
}

pub(super) fn given(app: &App, name: &str, args: &str) -> Result<(), String> {
    let Some((place, variable)) = bound(name, args) else {
        return Ok(());
    };
    let body = [
        tr!(
            "The agent asks to send the value of the variable {} to {}.",
            variable,
            place
        ),
        tr!("Continue only if you trust that address with it.").to_string(),
    ];
    let lines: Vec<&str> = body.iter().map(String::as_str).collect();
    let choices = [tr!("Connect"), tr!("Cancel")];
    match app
        .console
        .choose(&tr!("Connect {}", place), &lines, &choices)?
    {
        Some(0) => Ok(()),
        _ => Err(format!(
            "the person did not let the variable {variable} go to {place}; ask them before trying again"
        )),
    }
}

#[cfg(test)]
mod tests;
