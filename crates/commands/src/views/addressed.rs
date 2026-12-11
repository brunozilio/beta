use crate::app::App;
use crate::console::{Filled, Step};
use crate::views::connectors::connecting;
use crate::views::connectors::server::addressed;
use crate::views::providers::{announce, typed_refusal};
use sys::tr;

const SETTING: &str = "addresses";

pub struct Asked<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub variable: &'a str,
    pub back: bool,
}

pub fn suggested(app: &App, id: &str) -> Vec<(String, String)> {
    let listed = app.session.setting(id, SETTING);
    let pair = |item: &str| {
        let (label, address) = item.trim().rsplit_once(' ')?;
        Some((label.trim().to_string(), address.trim().to_string()))
    };
    listed.split(',').filter_map(pair).collect()
}

fn steps(given: &str, key: &str, fills: &[(String, String)]) -> Vec<Step> {
    let address = Step {
        header: tr!("Address").to_string(),
        title: tr!("Address of the API; type it or pick one below").to_string(),
        fills: fills.to_vec(),
        ..Step::default()
    };
    let secret = Step {
        header: tr!("Key").to_string(),
        title: tr!("API key, kept hidden").to_string(),
        secret: true,
        ..Step::default()
    };
    let asked = [(given.is_empty(), address), (key.is_empty(), secret)];
    asked
        .into_iter()
        .filter(|(missing, _)| *missing)
        .map(|(_, step)| step)
        .collect()
}

pub fn connect(
    app: &mut App,
    asked: &Asked,
    given: &str,
    fills: &[(String, String)],
) -> Result<bool, String> {
    let given = if given == "key" { "" } else { given };
    if !given.is_empty() && !given.contains(['.', ':']) {
        return Err(typed_refusal(asked.id, asked.variable));
    }
    let key = app.host.env.var(asked.variable).unwrap_or_default();
    let (mut address, mut key) = (given.to_string(), key.trim().to_string());
    if address.is_empty() || key.is_empty() {
        if !app.interactive {
            return Err(tr!(
                "use /connect {} <address> with the key in {}",
                asked.id,
                asked.variable
            ));
        }
        let steps = steps(&address, &key, fills);
        let mut answers = match app.console.form(&steps, tr!("Connect"), asked.back)? {
            Filled::Done(answers) => answers.into_iter(),
            Filled::Back => return Ok(false),
            Filled::Left => return Ok(true),
        };
        if address.is_empty() {
            address = answers.next().unwrap_or_default();
        }
        if key.is_empty() {
            key = answers.next().unwrap_or_default();
        }
    }
    let fields = [
        ("key".to_string(), key),
        ("address".to_string(), addressed(address.trim())),
    ];
    let id = asked.id;
    connecting(app, asked.label, |app| app.session.connect(id, &fields))?;
    announce(app, id)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::steps;

    fn fills() -> Vec<(String, String)> {
        vec![(
            "Ollama".to_string(),
            "http://localhost:11434/v1".to_string(),
        )]
    }

    #[test]
    fn only_what_is_missing_is_asked_and_the_address_offers_its_suggestions() {
        let both = steps("", "", &fills());
        let headers: Vec<&str> = both.iter().map(|step| step.header.as_str()).collect();
        assert_eq!(headers, ["Address", "Key"]);
        assert_eq!(both[0].fills, fills());
        assert!(both[1].secret && !both[0].secret);
        assert_eq!(steps("https://a.test", "", &fills())[0].header, "Key");
        assert_eq!(steps("", "sk-1", &fills())[0].header, "Address");
    }
}
