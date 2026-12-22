use crate::app::gateways::Gateways;
use crate::app::launcher;
use crate::app::plugins::{self, Keeper};
use remote::daemon::{Pages, Web};
use remote::people;
use remote::process::{self, Served};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use words::tr;

const PHONES: &str = "phones";

pub fn daemon(home: &str, stays: bool) -> Result<(), String> {
    local::private_folder(Path::new(home))?;
    let loaded = plugins::added(Vec::new(), home);
    let gateways = Arc::new(Gateways::new(home, loaded.gateways));
    let keeper = Arc::new(Keeper::new(home));
    let site = Arc::new(crate::served::Served::new(home));
    let pages = crate::served::Paged {
        home: PathBuf::from(home),
        keeper: keeper.clone(),
        site: site.clone(),
    };
    let begin = {
        let (home, keeper, gateways) = (home.to_string(), keeper.clone(), gateways.clone());
        let site = site.clone();
        Box::new(move |_| {
            plugins::retire_board(&home);
            keeper.adopt(&launcher::inherited());
            keeper.watch();
            site.begin();
            crate::watching::start(&home, loaded.signers, gateways);
        })
    };
    let busy = {
        let (home, keeper, site) = (home.to_string(), keeper.clone(), site.clone());
        let active = move || crate::watching::active(&local::files::Files, &home);
        Arc::new(move || {
            stays || active() || site.running().is_some() || !keeper.running().is_empty()
        })
    };
    let working = {
        let site = site.clone();
        Arc::new(move || site.working())
    };
    let served = Served {
        gateway: Arc::new(move |agent: Option<u16>| phones(&gateways, agent)),
        events: crate::watching::events(home),
        identity: Arc::new(people::Keyed {
            home: PathBuf::from(home),
        }),
        team: crate::served::team(home),
        pages: Arc::new(pages),
        web: site,
        begin,
        busy,
        working,
        lends: crate::served::lends(home),
    };
    process::serve(Path::new(home), served)
}

fn phones(gateways: &Gateways, agent: Option<u16>) -> Result<u16, String> {
    let Some(found) = gateways.find(PHONES) else {
        return Err(tr!(
            "Remote control comes in a plugin: install it with /plugins install <folder>, then run /remote-control again."
        )
        .to_string());
    };
    let Some(agent) = agent else {
        return found.close().map(|()| 0);
    };
    let given = json::Value::Object(vec![(
        "agent".to_string(),
        json::Value::Number(f64::from(agent)),
    )]);
    let opened = found.open(&given)?;
    let port = opened.get("port").and_then(json::Value::as_f64);
    let port = port.filter(|port| (1.0..=65535.0).contains(port));
    port.map(|port| port as u16)
        .ok_or_else(|| tr!("The remote control plugin opened no port for phones.").to_string())
}
