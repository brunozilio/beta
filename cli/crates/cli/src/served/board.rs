use super::people::Roll;
use access::Principal;
use board::{Board, Opening, Person, Stream};
use remote::audit::By;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use web::{Answer, Asked, Events, Heard};

pub struct Boarding(pub Arc<Board>);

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
        By { who, via: "web" }.note(&home, did, fields);
    })
}

pub fn lends(home: &str) -> remote::process::Lends {
    let home = std::path::PathBuf::from(home);
    Arc::new(move |who| {
        let environment = crate::app::launcher::inherited();
        board::lends(&home, environment, &person(who, false))
    })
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
        people: Arc::new(Roll {
            home: home.to_path_buf(),
        }),
    })
    .inspect(|board| {
        let random = Arc::new(local::random::Random);
        board.sign_ons(Arc::new(super::idp::Idp::new(home, random)));
    })
}

impl web::Board for Boarding {
    fn answer(&self, asked: &Asked, principal: &Principal, alone: bool) -> Answer {
        let asked = board::Asked {
            method: &asked.method,
            path: &asked.path,
            query: &asked.query,
            body: &asked.body,
        };
        let reply = self.0.answer(&asked, &person(principal, alone));
        Answer {
            status: reply.status,
            kind: reply.kind,
            body: reply.body,
        }
    }

    fn listen(&self, principal: &Principal, alone: bool, query: &str) -> Events {
        let mut stream = self.0.listen(person(principal, alone), query);
        Box::new(move |wait| heard(&mut stream, wait))
    }
}

#[cfg(test)]
mod tests;
