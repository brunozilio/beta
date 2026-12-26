use crate::app::plugins::{Loaded, Shelf};
use crate::app::workspace::{Prepared, session};
use builtin::tools::workflow::Desk;
use commands::{Host, Started};
use std::sync::Arc;

type Assembled<'a> = (Started<'a>, Shelf, Vec<String>);

pub(crate) fn assembled<'a>(
    loaded: &Loaded,
    host: &'a Host<'a>,
    (prepared, desk): (&Prepared, &Arc<Desk>),
) -> Result<Assembled<'a>, String> {
    let services = builtin::tools::connector::load(&prepared.config, host.env, host.lent.vault)?;
    let lent = crate::app::machine::lent(&host.home, &services);
    let services = builtin::tools::connector::Shared::new(services)
        .signed_by(loaded.signers.clone())
        .granted_by(crate::app::machine::grants(), lent);
    let opened = session(
        (loaded.providers.clone(), &loaded.brought),
        &services,
        host,
        (prepared, desk),
    )?;
    let shelf = Shelf::new(&host.home, loaded.plugged.clone(), loaded.sign_ins.clone())
        .with_roles(loaded.brought.roles.clone())
        .trailed(&prepared.trail);
    let problems = opened.problems.clone();
    Ok((
        opened.started(services, loaded.catalog.clone()),
        shelf,
        problems,
    ))
}
