use std::io::{self, BufRead, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::thread;

use json::Value;

use crate::line;
use crate::link::client::dial;
use crate::link::viewer::carried;
use crate::roles::Role;
use crate::value::{kind, object, string};

pub type Trust = Box<dyn FnMut() -> Result<(), String> + Send>;

pub struct Relay<'a> {
    pub home: &'a Path,
    pub root: &'a str,
    pub trusted: bool,
    pub environment: Vec<(String, String)>,
    pub trust: Trust,
}

pub fn refused(mut output: impl Write, problem: &str) -> io::Result<()> {
    let told = object(vec![("type", string("error")), ("text", string(problem))]);
    line::send(&mut output, &told.to_json())?;
    output.flush()
}

impl Relay<'_> {
    pub fn run(
        self,
        input: impl BufRead + Send + 'static,
        mut output: impl Write,
    ) -> Result<(), String> {
        let socket = dial(self.home)?;
        let key = Role::Viewer.held(self.home)?;
        let hello = object(vec![("type", string("view")), ("key", string(key))]);
        let lost = |e: io::Error| format!("the daemon closed the connection: {e}");
        line::send(&socket, &hello.to_json()).map_err(lost)?;
        let linked = object(vec![
            ("type", string("linked")),
            ("root", string(self.root)),
            ("trusted", Value::Bool(self.trusted)),
        ]);
        line::send(&mut output, &linked.to_json()).map_err(lost)?;
        output.flush().map_err(lost)?;
        let sending = socket.try_clone().map_err(lost)?;
        let (environment, trust) = (self.environment, self.trust);
        thread::spawn(move || {
            let _ = inward(input, &sending, &environment, trust);
            let _ = sending.shutdown(Shutdown::Both);
        });
        let _ = outward(&socket, output);
        let _ = socket.shutdown(Shutdown::Both);
        Ok(())
    }
}

fn inward(
    input: impl BufRead,
    socket: &TcpStream,
    environment: &[(String, String)],
    mut trust: Trust,
) -> io::Result<()> {
    for text in input.lines() {
        let text = text?;
        let mut value = json::parse(&text).unwrap_or(Value::Null);
        match kind(&value) {
            "trust" => {
                if let Err(problem) = trust() {
                    return Err(io::Error::other(problem));
                }
            }
            "start" => {
                if let Value::Object(fields) = &mut value {
                    fields.retain(|(name, _)| name != "environment");
                    fields.push(("environment".to_string(), carried(environment)));
                }
                line::send(socket, &value.to_json())?;
            }
            _ => line::send(socket, &text)?,
        }
    }
    Ok(())
}

fn outward(mut socket: &TcpStream, mut output: impl Write) -> io::Result<()> {
    let mut piece = [0; 16 * 1024];
    loop {
        let read = socket.read(&mut piece)?;
        if read == 0 {
            return Ok(());
        }
        output.write_all(&piece[..read])?;
        output.flush()?;
    }
}

#[cfg(test)]
mod tests;
