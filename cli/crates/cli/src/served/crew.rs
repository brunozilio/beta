use access::Principal;
use board::Seen;
use json::Value;
use web::Door;
use worker::Hub;

pub struct Crew {
    pub hub: Hub,
    pub door: Door,
}

impl web::Crew for Crew {
    fn answer(
        &self,
        what: &str,
        (_, link): (&Principal, &str),
        asked: &Value,
        bytes: &[u8],
    ) -> (u16, Value) {
        self.hub.answer(what, (link, asked), bytes)
    }
}

impl board::Workers for Crew {
    fn online(&self) -> Vec<Seen> {
        let each = self.hub.online().into_iter().map(|seen| Seen {
            id: seen.id,
            name: seen.name,
            cores: seen.cores,
            memory: seen.memory,
            processor: seen.processor,
            used: seen.used,
            lacks: seen.lacks,
        });
        each.collect()
    }

    fn dismiss(&self, id: &str) {
        let online = self.hub.online();
        if let Some(seen) = online.iter().find(|seen| seen.id == id) {
            self.door.disconnect(&seen.link);
        }
        self.hub.dismiss(id);
    }

    fn forget(&self, task: &str) {
        self.hub.forget(task);
    }
}
