use crate::trail::by_hand;
use std::io::Write;
use std::path::Path;
use words::tr;

const SIGN_IN: &str = "sign-in";

pub fn asked(args: &[String]) -> Result<Option<String>, String> {
    match args {
        [first, provider] if first == SIGN_IN && !provider.starts_with('-') => {
            Ok(Some(provider.clone()))
        }
        [first, ..] if first == SIGN_IN => Err(help()),
        _ => Ok(None),
    }
}

pub fn help() -> String {
    tr!(
        "{0} sign-in <provider> prints the sign-in of that provider kept on this machine, to lend it to a run elsewhere, such as CI: keep what it prints in a secret and set it as the variable it names. A run that finds the variable connects the provider with it and saves nothing. Sign in on a home of its own first ({1}=<folder> {0}, then /provider <provider>) so the copy never renews the sign-in of this machine.",
        sys::brand::name(),
        sys::brand::variable("HOME")
    )
}

pub fn run(provider: &str) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let (store, vault) = crate::app::startup::stores(&home);
    let config = builtin::store::Store::config(&store)?;
    let exported = builtin::signin::export(config.as_ref(), vault.as_ref(), provider)?;
    by_hand(
        Path::new(&home),
        "sign-in export",
        &[("provider", provider)],
    );
    written(
        provider,
        &exported,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    Ok(())
}

fn written(provider: &str, exported: &str, out: &mut dyn Write, told: &mut dyn Write) {
    let _ = writeln!(out, "{exported}");
    let _ = writeln!(
        told,
        "{}",
        tr!(
            "keep it in a secret and set it as {}; it holds the credentials of this sign-in",
            builtin::signin::variable(provider)
        )
    );
}

#[cfg(test)]
mod tests;
