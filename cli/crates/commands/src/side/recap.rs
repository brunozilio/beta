use super::{SMALL, asked, spoken};
use harness::Session;

const SEEN_CHARS: usize = 8_000;

pub fn recap(session: &mut Session) -> Result<String, String> {
    if session.messages().is_empty() {
        return Err("there is nothing to recap yet".to_string());
    }
    let seen = format!(
        "<session>\n{}\n</session>",
        spoken(session.messages(), SEEN_CHARS)
    );
    let reply = asked(
        session,
        ("recap", Some(SMALL)),
        builtin::prompts::RECAP,
        seen,
    )?;
    let said = reply.trim();
    if said.is_empty() {
        return Err("the model gave no recap; try /recap again".to_string());
    }
    Ok(said.to_string())
}
