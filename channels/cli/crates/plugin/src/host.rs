use crate::codec::{Fields, get};
use crate::gateway::Gateway;
use crate::manifest::Manifest;
use crate::peer::{Answer, Asked, Fault, Handler, Party, Peer};
use crate::provider::{Declared, Remote, lent};
use crate::written::{Written, taken};
use json::Value;
use sdk::{Provider, Signer};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

pub const DESCRIBE: &str = "describe";
pub const PROTOCOL: u64 = 1;
const STARTING: Duration = Duration::from_secs(10);

pub struct Opened {
    pub manifest: Manifest,
    pub peer: Arc<Peer>,
    pub providers: Vec<Arc<dyn Provider>>,
    pub signers: Vec<Arc<dyn Signer>>,
    pub gateways: Vec<Arc<dyn Gateway>>,
    pub connectors: Vec<Value>,
    pub watches: Vec<Value>,
    pub words: Vec<(String, String)>,
    pub skills: Vec<Written>,
    pub agents: Vec<Written>,
}

struct Closed;

impl Handler for Closed {
    fn handle(&self, peer: &Peer, asked: Asked<'_>) -> Answer {
        Err(Fault::from(format!(
            "the program takes no {} from the plugin {}",
            asked.method,
            peer.name()
        )))
    }
}

struct Described {
    providers: Vec<Declared>,
    signers: Vec<String>,
    gateways: Vec<String>,
    connectors: Vec<Value>,
    watches: Vec<Value>,
    words: Vec<(String, String)>,
    skills: Vec<Written>,
    agents: Vec<Written>,
}

fn optional<T: crate::codec::Wire>(answer: &Value, name: &str) -> Result<Vec<T>, String> {
    let found: Option<Vec<T>> = get(answer, name)?;
    Ok(found.unwrap_or_default())
}

fn words(answer: &Value) -> Result<Vec<(String, String)>, String> {
    let languages = answer
        .get("words")
        .and_then(Value::as_object)
        .unwrap_or_default();
    let text = |(language, text): &(String, Value)| match text.as_str() {
        Some(text) => Ok((language.clone(), text.to_string())),
        None => Err(format!("words: the {language} texts are not text")),
    };
    languages.iter().map(text).collect()
}

fn described(manifest: &Manifest, answer: &Value) -> Result<Described, String> {
    let protocol: u64 = get(answer, "protocol")?;
    if protocol != PROTOCOL {
        return Err(format!(
            "the plugin {} speaks protocol {protocol} and this program speaks {PROTOCOL}; install the version of the plugin made for this program",
            manifest.name
        ));
    }
    Ok(Described {
        providers: optional(answer, "providers")?,
        signers: optional(answer, "signers")?,
        gateways: optional(answer, "gateways")?,
        connectors: optional(answer, "connectors")?,
        watches: optional(answer, "watches")?,
        words: words(answer)?,
        skills: taken(answer, "skills")?,
        agents: taken(answer, "agents")?,
    })
}

pub fn party(name: &str) -> Party {
    Party::new(
        name,
        &format!("the plugin {name}"),
        "reinstall it with /plugins or restart the program",
    )
}

pub fn guest() -> Party {
    Party::new("program", "the program", "restart the program")
}

pub fn open(
    manifest: Manifest,
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
) -> Result<Opened, String> {
    let peer = Peer::start(party(&manifest.name), reader, writer, Arc::new(Closed));
    let asked = Fields::new()
        .with("protocol", &PROTOCOL)
        .with("program", &sys::brand::name().to_string())
        .done();
    let answer = peer.ask_within(DESCRIBE, asked, STARTING)?;
    let described = described(&manifest, &answer).map_err(|error| {
        format!(
            "the plugin {} described itself wrongly: {error}",
            manifest.name
        )
    })?;
    let providers = described.providers.into_iter();
    let providers = providers
        .map(|each| Arc::new(Remote::new(Arc::clone(&peer), each, lent)) as Arc<dyn Provider>);
    let signers = described.signers.into_iter().map(|scheme| {
        Arc::new(crate::signer::Remote::new(Arc::clone(&peer), scheme)) as Arc<dyn Signer>
    });
    let gateways = described.gateways.into_iter().map(|name| {
        Arc::new(crate::gateway::Remote::new(Arc::clone(&peer), name)) as Arc<dyn Gateway>
    });
    Ok(Opened {
        providers: providers.collect(),
        signers: signers.collect(),
        gateways: gateways.collect(),
        connectors: described.connectors,
        watches: described.watches,
        words: described.words,
        skills: described.skills,
        agents: described.agents,
        manifest,
        peer,
    })
}
