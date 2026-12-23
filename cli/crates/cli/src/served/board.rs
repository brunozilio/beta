use super::browsers::Browsers;
use super::people::Roll;
use access::{Permission, Principal};
use board::{Board, Group, Opening, Person, Scope, Stream};
use builtin::agents::choices::SMALL;
use json::Value;
use remote::audit::By;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use web::{Allowance, Answer, Asked, Events, Heard};

const MCP: &str = "mcp";

pub struct Boarding {
    pub board: Arc<Board>,
    pub browsers: Arc<Browsers>,
}

fn browses(principal: &Principal, allowance: &Allowance) -> bool {
    let given = allowance.scopes.iter().any(|scope| scope == "browser");
    given && allowance.squad.is_none() && principal.may(Permission::Drive)
}

pub(super) fn person(principal: &Principal, alone: bool) -> Person {
    Person {
        id: principal.id.clone(),
        name: principal.name.clone(),
        role: principal.role,
        alone,
    }
}

fn heard(stream: &mut Stream, wait: Duration) -> Heard {
    match stream.next(wait) {
        board::Heard::Said(text) => Heard::Said(text),
        board::Heard::Nothing => Heard::Nothing,
        board::Heard::Over => Heard::Over,
    }
}

fn noted(home: &Path) -> board::Noted {
    let home = home.to_path_buf();
    Arc::new(move |person, did, fields| {
        let who = Principal {
            id: person.id.clone(),
            name: person.name.clone(),
            role: person.role,
        };
        let through = fields.contains(&("via", MCP));
        let via = if through { MCP } else { "web" };
        let told = fields.iter().filter(|(name, _)| *name != "via");
        By { who, via }.note(&home, did, &told.copied().collect::<Vec<_>>());
    })
}

pub fn lends(home: &str) -> remote::process::Lends {
    let home = std::path::PathBuf::from(home);
    Arc::new(move |who| {
        let environment = crate::app::launcher::inherited();
        board::lends(&home, environment, &person(who, false))
    })
}

fn smalls() -> impl Iterator<Item = (String, String)> {
    let tiers = providers::all().into_iter().flat_map(|each| each.tiers);
    let small = tiers.filter(|[_, tier, _]| *tier == SMALL);
    small.map(|[provider, _, model]| (provider.to_string(), format!("{provider}:{model}")))
}

pub fn opened(
    home: &Path,
    workspace: &str,
    mut environment: Vec<(String, String)>,
) -> Result<Arc<Board>, String> {
    let program = std::env::current_exe()
        .map_err(|error| format!("cannot find the running program: {error}"))?;
    let named = remote::process::home_variable();
    environment.push((named, home.to_string_lossy().into_owned()));
    Board::open(Opening {
        home: home.to_path_buf(),
        program,
        workspace: workspace.into(),
        environment,
        http: Arc::new(local::http::Http),
        random: Arc::new(local::random::Random),
        noted: noted(home),
        people: Arc::new(Roll::at(home)),
    })
    .inspect(|board| {
        board.sized(smalls());
        let random = Arc::new(local::random::Random);
        board.updated_by(Arc::new(super::updates::Releases::here()));
        board.gauged(Arc::new(super::gauges::Meters::at(home)));
        board.sign_ons(Arc::new(super::idp::Idp::new(home, random)));
    })
}

fn granted(name: &str) -> Option<Group> {
    Some(match name {
        "see" => Group::See,
        "work" => Group::Work,
        "approve" => Group::Approve,
        "accounts" => Group::Accounts,
        "browser" => Group::Browser,
        "manage" => Group::Manage,
        _ => return None,
    })
}

fn scope(allowance: &Allowance) -> Scope {
    let groups = allowance.scopes.iter().filter_map(|name| granted(name));
    Scope {
        groups: groups.collect(),
        squad: allowance.squad.clone(),
        address: allowance.address.clone(),
        client: allowance.client.clone(),
    }
}

impl web::Board for Boarding {
    fn squads(&self, principal: &Principal, alone: bool) -> Value {
        self.board.squads_seen(&person(principal, alone))
    }

    fn tools(&self, principal: &Principal, alone: bool, allowance: &Allowance) -> Vec<Value> {
        let person = person(principal, alone);
        let mut tools = self.board.tools(&person, &scope(allowance));
        if browses(principal, allowance) {
            tools.extend(browser::served::offered());
        }
        tools
    }

    fn used(
        &self,
        principal: &Principal,
        alone: bool,
        allowance: &Allowance,
        asked: (&str, &Value),
    ) -> Result<Value, String> {
        if browser::served::offers(asked.0) && browses(principal, allowance) {
            return self.browsers.call(principal, &allowance.client, asked);
        }
        let person = person(principal, alone);
        self.board.used(&person, &scope(allowance), asked)
    }

    fn answer(&self, asked: &Asked, principal: &Principal, alone: bool) -> Answer {
        let asked = board::Asked {
            method: &asked.method,
            path: &asked.path,
            query: &asked.query,
            body: &asked.body,
        };
        let reply = self.board.answer(&asked, &person(principal, alone));
        Answer {
            status: reply.status,
            kind: reply.kind,
            body: reply.body,
            lasting: reply.lasting,
        }
    }

    fn locked(&self) -> bool {
        self.board.locked()
    }

    fn listen(&self, principal: &Principal, alone: bool, query: &str) -> Events {
        let mut stream = self.board.listen(person(principal, alone), query);
        Box::new(move |wait| heard(&mut stream, wait))
    }
}

#[cfg(test)]
mod tests;
