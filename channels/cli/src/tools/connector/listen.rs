use super::lookup::fresh;
use super::mcp::{Conn, EVENTS};
use super::wire::{Wire, signed};
use super::{Kind, Service, grant};
use sdk::ports::Vault;

pub use super::mcp::{EventType, Heard, Listening};

fn reached(wire: &Wire, vault: &dyn Vault, service: &Service) -> Result<Service, String> {
    if service.kind != Kind::Mcp {
        return Err(format!(
            "{} is not an MCP service; only an MCP service sends events",
            service.name
        ));
    }
    let mut service = service.clone();
    if let Some(renewed) = fresh(wire.http, &service, wire.clock.now_ms())? {
        grant::keep(vault, &service.name, Some(&renewed))?;
        service.grant = Some(renewed);
    }
    Ok(service)
}

pub fn event_types(
    wire: &Wire,
    vault: &dyn Vault,
    service: &Service,
) -> Result<Vec<EventType>, String> {
    let service = reached(wire, vault, service)?;
    let headers = signed(&service, &[])?;
    Conn::open(wire.http, &service.url, &headers)?.event_types()
}

pub fn listened(
    (wire, vault): (&Wire, &dyn Vault),
    service: &Service,
    listening: &Listening,
    push: bool,
) -> Result<Heard, String> {
    let service = reached(wire, vault, service)?;
    let headers = signed(&service, &[])?;
    let mut conn = Conn::open(wire.http, &service.url, &headers)?;
    if !conn.offers(EVENTS) {
        return Err(format!("{} offers no events", service.name));
    }
    conn.heard(listening, push)
}
