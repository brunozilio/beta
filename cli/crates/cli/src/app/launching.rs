use super::launcher;
use super::workspace::Prepared;
use builtin::tools::workflow::Desk;
use builtin::workflows::Granted;
use commands::App;
use local::shell::Grant;
use std::env;
use std::sync::Arc;

pub(crate) fn desk(home: &str, grant: Grant) -> Result<Arc<Desk>, String> {
    let mut environment = launcher::inherited();
    environment.push((remote::process::within(), "agent".to_string()));
    let runner = builtin::workflows::Runner {
        granted: Granted::by(move |line| grant.allow(line)),
        program: program()?,
        home: home.to_string(),
        environment,
    };
    Ok(Arc::new(Desk {
        runner,
        personal: env::var("HOME").unwrap_or_default(),
    }))
}

pub(crate) fn offered(
    app: &mut App,
    desk: &Arc<Desk>,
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
    let path = env::current_exe()
        .map_err(|error| format!("cannot find this program to start a workflow: {error}"))?;
    Ok(path.to_string_lossy().into_owned())
}
