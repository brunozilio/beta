use super::{Host, Parts, Resumed, Session};
use json::Value;

impl<'a> Session<'a> {
    pub fn open_as(
        parts: Parts<'a>,
        host: &'a Host<'a>,
        id: &str,
        resumed: Option<Resumed>,
        metadata: Value,
    ) -> Result<Self, String> {
        if !crate::ids::valid(id) {
            return Err(format!(
                "`{id}` is not a session id; use letters, digits, hyphens and underscores"
            ));
        }
        let mut session = Session::unopened(parts, host)?;
        session.rename(id.to_string());
        session.set_metadata(metadata);
        let resuming = resumed.is_some();
        if let Some(resumed) = resumed {
            session.restore(resumed);
        }
        session.fire(&sdk::hook::Event::SessionStart { resumed: resuming });
        Ok(session)
    }
}
