use crate::codec::{Fields, get};
use crate::gateway::Gateway;
use crate::manifest::Manifest;
use crate::model::Model;
use crate::peer::{Answer, Asked, Fault, Handler, Party, Peer};
use crate::provider::{Declared, Remote, Signs, lent};
use crate::written::{Written, taken};
use json::Value;
use sdk::Provider;
use signing::Signer;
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
    pub sign_ins: Vec<Signs>,
    pub tiers: Vec<[String; 3]>,
    pub signers: Vec<Arc<dyn Signer>>,
    pub gateways: Vec<Arc<dyn Gateway>>,
    pub connectors: Vec<Value>,
    pub watches: Vec<Value>,
    pub words: Vec<(String, String)>,
    pub skills: Vec<Written>,
    pub agents: Vec<Written>,
    pub workflows: Vec<crate::written::Flow>,
    pub tools: Vec<crate::tool::Remote>,
    pub hooks: Vec<crate::hook::Remote>,
    pub models: Vec<Model>,
}

struct Closed;

impl Handler for Closed {
    fn handle(&self, peer: &Arc<Peer>, asked: Asked<'_>) -> Answer {
        Err(Fault::from(format!(
            "the program takes no {} from the plugin {}",
            asked.method,
            peer.name()
        )))
    }
}

struct Described {
    providers: Vec<Declared>,
    tiers: Vec<[String; 3]>,
    signers: Vec<String>,
    gateways: Vec<String>,
    connectors: Vec<Value>,
    watches: Vec<Value>,
    words: Vec<(String, String)>,
    skills: Vec<Written>,
    agents: Vec<Written>,
    workflows: Vec<crate::written::Flow>,
    tools: Vec<crate::tool::Declared>,
    hooks: Vec<crate::hook::Declared>,
    models: Vec<Model>,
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

fn tiers(answer: &Value) -> Result<Vec<[String; 3]>, String> {
    let listed: Vec<Vec<String>> = optional(answer, "tiers")?;
    let tier = |each: Vec<String>| {
        <[String; 3]>::try_from(each)
            .map_err(|_| "tiers: each is a provider, a tier and a model".to_string())
    };
    listed.into_iter().map(tier).collect()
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
        tiers: tiers(answer)?,
        signers: optional(answer, "signers")?,
        gateways: optional(answer, "gateways")?,
        connectors: optional(answer, "connectors")?,
        watches: optional(answer, "watches")?,
        words: words(answer)?,
        skills: taken(answer, "skills")?,
        agents: taken(answer, "agents")?,
        workflows: crate::written::flows(answer)?,
        tools: crate::tool::taken(answer)?,
        hooks: crate::hook::taken(answer)?,
        models: crate::model::taken(answer)?,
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
    let remotes: Vec<Arc<Remote>> = described
        .providers
        .into_iter()
        .map(|each| Arc::new(Remote::new(Arc::clone(&peer), each, lent)))
        .collect();
    let providers: Vec<Arc<dyn Provider>> = remotes
        .iter()
        .map(|each| Arc::clone(each) as Arc<dyn Provider>)
        .collect();
    let sign_ins = remotes.into_iter().map(Signs::new).collect();
    let signers = described.signers.into_iter().map(|scheme| {
        Arc::new(crate::signer::Remote::new(Arc::clone(&peer), scheme)) as Arc<dyn Signer>
    });
    let gateways = described.gateways.into_iter().map(|name| {
        Arc::new(crate::gateway::Remote::new(Arc::clone(&peer), name)) as Arc<dyn Gateway>
    });
    let tools = described
        .tools
        .into_iter()
        .map(|each| crate::tool::Remote::new(Arc::clone(&peer), each))
        .collect::<Result<Vec<_>, String>>()?;
    let hooks = described
        .hooks
        .into_iter()
        .map(|each| crate::hook::Remote::new(Arc::clone(&peer), each));
    Ok(Opened {
        tools,
        hooks: hooks.collect(),
        models: described.models,
        providers,
        sign_ins,
        tiers: described.tiers,
        signers: signers.collect(),
        gateways: gateways.collect(),
        connectors: described.connectors,
        watches: described.watches,
        words: described.words,
        skills: described.skills,
        agents: described.agents,
        workflows: described.workflows,
        manifest,
        peer,
    })
}
