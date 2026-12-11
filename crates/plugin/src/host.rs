use crate::codec::{Fields, Wire, get};
use crate::manifest::Manifest;
use crate::peer::{Answer, Asked, Fault, Handler, Peer};
use crate::provider::{Declared, Remote};
use json::Value;
use sdk::Provider;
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

fn described(manifest: &Manifest, answer: &Value) -> Result<Vec<Declared>, String> {
    let protocol: u64 = get(answer, "protocol")?;
    if protocol != PROTOCOL {
        return Err(format!(
            "the plugin {} speaks protocol {protocol} and this program speaks {PROTOCOL}; install the version of the plugin made for this program",
            manifest.name
        ));
    }
    let providers: Option<Vec<Declared>> = get(answer, "providers")?;
    Ok(providers.unwrap_or_default())
}

pub fn open(
    manifest: Manifest,
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
) -> Result<Opened, String> {
    let peer = Peer::start(&manifest.name, reader, writer, Arc::new(Closed));
    let asked = Fields::new()
        .with("protocol", &PROTOCOL)
        .with("program", &sys::brand::name().to_string())
        .done();
    let answer = peer.ask_within(DESCRIBE, asked, STARTING)?;
    let declared = described(&manifest, &answer).map_err(|error| {
        format!(
            "the plugin {} described itself wrongly: {error}",
            manifest.name
        )
    })?;
    let providers = declared
        .into_iter()
        .map(|each| Arc::new(Remote::new(Arc::clone(&peer), each)) as Arc<dyn Provider>)
        .collect();
    Ok(Opened {
        manifest,
        peer,
        providers,
    })
}

pub fn description(providers: &[Arc<dyn Provider>]) -> Value {
    let declared: Vec<Declared> = providers.iter().map(|each| Declared::of(&**each)).collect();
    Fields::new()
        .with("protocol", &PROTOCOL)
        .value("providers", declared.put())
        .done()
}
