use super::launcher::{self, Detacher};
use super::workspace::Prepared;
use crate::trail::Trail;
use builtin::workflows::Granted;
use commands::App;
use local::shell::Grant;
use std::env;
use std::sync::Arc;

fn detacher(
    home: &str,
    root: &str,
    (grant, trail): (Grant, &Arc<Trail>),
) -> Result<Detacher, String> {
    Ok(Detacher {
        program: program()?,
        home: home.to_string(),
        root: root.to_string(),
        environment: launcher::inherited(),
        grant,
        trail: Arc::clone(trail),
    })
}

pub(crate) type Launchers = (
    Arc<dyn builtin::background::Launcher>,
    Arc<builtin::tools::workflow::Desk>,
);

pub(crate) fn launchers(
    home: &str,
    root: &str,
    (grant, trail): (Grant, &Arc<Trail>),
) -> Result<Launchers, String> {
    let ours = grant.clone();
    let mut environment = launcher::inherited();
    environment.push((remote::process::within(), "agent".to_string()));
    let runner = builtin::workflows::Runner {
        granted: Granted::by(move |line| ours.allow(line)),
        program: program()?,
        home: home.to_string(),
        environment,
    };
    let desk = builtin::tools::workflow::Desk {
        runner,
        personal: env::var("HOME").unwrap_or_default(),
    };
    Ok((
        Arc::new(detacher(home, root, (grant, trail))?),
        Arc::new(desk),
    ))
}

pub(crate) fn offered(
    app: &mut App,
    desk: &Arc<builtin::tools::workflow::Desk>,
    (prepared, [loaded, opened]): (&Prepared, [Vec<String>; 2]),
) -> Vec<String> {
    let files = app.host.lent.files;
    let folders = super::workspace::brought(&desk.runner.home, &prepared.folders);
    app.workflows =
        builtin::workflows::gathered(files, &folders, &desk.personal, &desk.runner.home);
    app.desk = Arc::clone(desk);
    app.menus(&[]);
    let found = app.workflows.problems.clone();
    [prepared.problems.clone(), loaded, opened, found].concat()
}

fn program() -> Result<String, String> {
    let path = env::current_exe().map_err(|error| {
        format!("cannot find this program to start a background agent: {error}")
    })?;
    Ok(path.to_string_lossy().into_owned())
}
