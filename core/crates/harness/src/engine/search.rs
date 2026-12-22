use super::{Engine, ctx};
use sdk::Hit;
use sdk::hook::NO_SEARCH;

impl Engine<'_> {
    pub(crate) fn searches(&self) -> bool {
        self.own.provider().web_search().is_some()
    }

    pub(crate) fn search(&self, query: &str) -> Result<Vec<Hit>, String> {
        let search = self.own.provider().web_search().ok_or(NO_SEARCH)?;
        let config = runtime::held(&self.own.config).clone();
        let call = search
            .search(&ctx(self.host, &self.own.settings), &config, query)
            .ok_or(NO_SEARCH)?;
        let reply = match &call.body {
            Some(body) => self.host.http.post(&call.url, &call.headers, body)?,
            None => self.host.http.get(&call.url, &call.headers)?,
        };
        if !(200..300).contains(&reply.status) {
            return Err(format!(
                "the search answered with status {}; try again or narrow the query",
                reply.status
            ));
        }
        let answer = json::parse(&reply.body)
            .map_err(|error| format!("the search answered something that is not JSON ({error})"))?;
        search.hits(&answer)
    }
}
