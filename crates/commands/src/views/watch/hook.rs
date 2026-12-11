use super::create::{saved, step};
use super::shelf;
use crate::app::App;
use crate::console::{Filled, Step};
use builtin::watches::{Hook, Signature, TOKEN_CHARS, Trigger, Watch, hooked_at, named};
use sys::tr;
use sys::words::translate;

const HEADER: &str = "X-Hub-Signature-256";

fn steps() -> Vec<Step> {
    let signed = tr!("HMAC-SHA256 of the body").to_string();
    vec![
        step(
            tr!("Name"),
            tr!("A short name: lowercase letters, digits and dashes"),
        ),
        step(
            tr!("Prompt"),
            tr!("What each run does with the event, as you would ask it"),
        ),
        Step {
            choices: vec![tr!("No signature").to_string(), signed.clone()],
            ..step(
                tr!("Signature"),
                tr!("Whether the sender signs each event with a shared secret"),
            )
        },
        Step {
            fills: vec![(HEADER.to_string(), HEADER.to_string())],
            needs: Some((2, signed.clone())),
            ..step(tr!("Header"), tr!("The header the signature comes in"))
        },
        Step {
            secret: true,
            needs: Some((2, signed)),
            ..step(
                tr!("Secret"),
                tr!("The secret the sender signs with, kept hidden"),
            )
        },
    ]
}

fn watch(app: &App, answers: &[String]) -> Result<Watch, String> {
    let [name, prompt, _, header, secret] = answers else {
        return Err(tr!("the form came back incomplete; try again").to_string());
    };
    let name = name.trim();
    named(name)?;
    if shelf(app).get(name).is_ok() {
        return Err(tr!("{} already exists; pick another name", name));
    }
    if prompt.trim().is_empty() {
        return Err(tr!("say what each run does").to_string());
    }
    let signature = (!secret.is_empty()).then(|| Signature {
        header: match header.trim() {
            "" => HEADER.to_string(),
            given => given.to_string(),
        },
        secret: secret.to_string(),
    });
    Ok(Watch {
        name: name.to_string(),
        folder: app.host.root.clone(),
        prompt: prompt.trim().to_string(),
        every: 0,
        paused: false,
        trigger: Trigger::Webhook(Hook {
            token: app.host.random.token(TOKEN_CHARS),
            signature,
        }),
    })
}

pub fn on_a_webhook(app: &mut App) -> Result<String, String> {
    let Filled::Done(answers) = app.console.form(&steps(), tr!("Create"), true)? else {
        return Ok(String::new());
    };
    let made = watch(app, &answers)?;
    let said = saved(app, &made)?;
    Ok(format!(
        "{said} {}",
        tr!("Its address shows when you open it in /watch.")
    ))
}

pub fn reached(app: &App, name: &str, hook: &Hook) -> String {
    let address = shelf(app).address();
    if !address.url.is_empty() {
        return tr!("address: {}", hooked_at(&address.url, name, hook));
    }
    match address.problem.is_empty() {
        true => tr!("no public address yet; the daemon opens one within 20 seconds").to_string(),
        false => tr!("no public address yet: {}", translate(&address.problem)),
    }
}

pub fn renewed(app: &App, mut watch: Watch) -> Result<String, String> {
    let Trigger::Webhook(hook) = &mut watch.trigger else {
        return Ok(String::new());
    };
    hook.token = app.host.random.token(TOKEN_CHARS);
    shelf(app).save(&watch)?;
    Ok(tr!(
        "{} has a new address; the old one no longer works.",
        watch.name
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_and_secret_are_asked_only_for_a_signed_webhook() {
        let steps = steps();
        let headers: Vec<&str> = steps.iter().map(|step| step.header.as_str()).collect();
        assert_eq!(headers, ["Name", "Prompt", "Signature", "Header", "Secret"]);
        let signed = Some((2, steps[2].choices[1].clone()));
        assert_eq!(
            (steps[3].needs.clone(), steps[4].needs.clone()),
            (signed.clone(), signed)
        );
        assert!(steps[4].secret && !steps[3].secret);
        assert_eq!(steps[3].fills[0].1, HEADER);
    }
}
