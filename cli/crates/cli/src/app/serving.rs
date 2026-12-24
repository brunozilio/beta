use crate::app::gateways::Gateways;
use crate::app::launcher;
use crate::app::plugins::{self, Keeper};
use remote::daemon::{Pages, Web};
use remote::process::{self, Served};
use std::path::Path;
use std::sync::Arc;

pub fn daemon(home: &str, stays: bool) -> Result<(), String> {
    local::private_folder(Path::new(home))?;
    let loaded = plugins::added(Vec::new(), home);
    let gateways = Arc::new(Gateways::new(home, loaded.gateways));
    let keeper = Arc::new(Keeper::new(home));
    let site = Arc::new(crate::served::Served::new(home));
    let begin = {
        let (home, keeper) = (home.to_string(), keeper.clone());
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
        events: crate::watching::events(home),
        pages: keeper,
        web: site,
        begin,
        busy,
        working,
        runs: Arc::new(crate::watching::running),
    };
    process::serve(Path::new(home), served)
}
