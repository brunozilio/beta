use super::{Kind, Service, Shared};
use crate::tools::connector::grant::{self, Grant};
use crate::tools::connector::mcp::union;
use crate::tools::connector::oauth;
use sdk::ToolCtx;
use sdk::ports::{Http, Vault};

pub fn listing(services: &[Service]) -> String {
    if services.is_empty() {
        return "No service is connected. The person connects one with /tools.".to_string();
    }
    let line = |each: &Service| format!("- {} ({}): {}", each.name, each.kind.label(), each.about);
    let lines: Vec<String> = services.iter().map(line).collect();
    format!("The connected services are:\n{}", lines.join("\n"))
}

pub fn found(services: &Shared, name: &str, kind: Kind) -> Result<Service, String> {
    let services = services.held();
    let known = services.iter().find(|each| each.name == name);
    let service =
        known.ok_or_else(|| format!("there is no service named {name}. {}", listing(&services)))?;
    let other = match service.kind {
        Kind::Mcp => "it is an MCP server: list its tools with ConnectorGet and use ConnectorCall",
        Kind::Rest => "it is a REST service: use ConnectorGet and ConnectorPost with a path",
        Kind::Browser => {
            "it is reached through the browser: load the browser-tools skill and open its links there"
        }
    };
    match service.kind == kind {
        true => Ok(service.clone()),
        false => Err(format!("{name} does not take this call; {other}")),
    }
}

fn kept(
    ctx: &ToolCtx,
    services: &Shared,
    service: &mut Service,
    fresh: Grant,
) -> Result<(), String> {
    grant::renew(ctx.vault, &service.name, &fresh)?;
    known(services, service, fresh);
    Ok(())
}

fn known(services: &Shared, service: &mut Service, fresh: Grant) {
    service.grant = Some(fresh);
    let mut all = services.held();
    if let Some(found) = all.iter_mut().find(|each| each.name == service.name) {
        *found = service.clone();
    }
}

fn due(service: &Service, now: i64) -> bool {
    match &service.grant {
        Some(held) if service.machine.is_some() => {
            held.access.is_empty() || grant::ended(held, now)
        }
        Some(held) => grant::stale(held, now),
        None => service.machine.is_some(),
    }
}

fn settled(
    (http, vault): (&dyn Http, &dyn Vault),
    service: &Service,
    now: i64,
) -> Result<Option<Grant>, String> {
    let other = |held: &Option<Grant>| {
        let kept = grant::of(vault, &service.name).ok().flatten()?;
        let same = held.as_ref().is_some_and(|held| held.access == kept.access);
        (!same && !kept.access.is_empty()).then_some(kept)
    };
    let mut service = service.clone();
    if let Some(kept) = other(&service.grant) {
        service.grant = Some(kept);
        if !due(&service, now) {
            return Ok(service.grant);
        }
    }
    match fresh(http, &service, now) {
        Ok(Some(renewed)) => {
            grant::renew(vault, &service.name, &renewed)?;
            Ok(Some(renewed))
        }
        Err(why) => match other(&service.grant).filter(|kept| !grant::ended(kept, now)) {
            Some(kept) => Ok(Some(kept)),
            None => Err(why),
        },
        none => none,
    }
}

pub fn renewed(
    (http, vault): (&dyn Http, &dyn Vault),
    service: &Service,
    now: i64,
) -> Result<Option<Grant>, String> {
    if !due(service, now) {
        return Ok(None);
    }
    let mut done = Ok(None);
    vault.alone(&service.name, &mut || {
        done = settled((http, vault), service, now);
    })?;
    done
}

fn fresh(http: &dyn Http, service: &Service, now: i64) -> Result<Option<Grant>, String> {
    let held = service.grant.clone().unwrap_or_default();
    if let Some(machine) = &service.machine {
        if !held.access.is_empty() && !grant::ended(&held, now) {
            return Ok(None);
        }
        let issued = oauth::issued(http, machine, &service.url, &held, now);
        let issued = issued.map_err(|why| format!("{} could not sign in: {why}", service.name))?;
        return Ok(Some(issued));
    }
    if service.grant.is_none() || !grant::stale(&held, now) {
        return Ok(None);
    }
    let renewed = grant::renewed(http, &held, now).map_err(|why| {
        format!(
            "the sign-in of {} ended ({why}); the person connects it again with /tools",
            service.name
        )
    })?;
    Ok(Some(renewed))
}

pub fn current(
    ctx: &ToolCtx,
    services: &Shared,
    name: &str,
    kind: Kind,
) -> Result<Service, String> {
    let mut service = found(services, name, kind)?;
    if service.headers.is_err() {
        return Ok(service);
    }
    if let Some(renewed) = renewed((ctx.http, ctx.vault), &service, ctx.clock.now_ms())? {
        known(services, &mut service, renewed);
    }
    Ok(service)
}

pub fn reading(name: &str) -> String {
    format!(
        "{name} was approved only to read; ask the person to ask an administrator for more in Accounts"
    )
}

pub fn changing(
    ctx: &ToolCtx,
    services: &Shared,
    name: &str,
    kind: Kind,
) -> Result<Service, String> {
    match services.only_reads(&found(services, name, kind)?) {
        true => Err(reading(name)),
        false => current(ctx, services, name, kind),
    }
}

pub fn widened(
    ctx: &ToolCtx,
    services: &Shared,
    service: &Service,
    wanted: &[String],
) -> Result<String, String> {
    let mut service = service.clone();
    let mut held = service.grant.clone().unwrap_or_default();
    let all = union(
        &held
            .scope
            .split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>(),
        wanted,
    );
    held.scope = all.join(" ");
    let said = match service.machine.is_some() {
        true => {
            held.access.clear();
            format!(
                "{} needs more access ({}); the next call asks for it, so make the call again",
                service.name, held.scope
            )
        }
        false => format!(
            "{} needs more access ({}); the person connects it again with /tools and the sign-in asks for it",
            service.name, held.scope
        ),
    };
    kept(ctx, services, &mut service, held)?;
    Ok(said)
}
#[cfg(test)]
mod tests;
