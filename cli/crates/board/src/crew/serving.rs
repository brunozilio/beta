use super::{CENTRAL, CHOSEN, MOST, busy};
use crate::board::Board;
use crate::flow::Flow;
use crate::routes::{Call, Refused, Told, refuse};
use crate::value::{figure, object, string, text, whole};
use json::Value;

pub(crate) const ROUTES: [&str; 3] = [
    "GET /api/server/workers",
    "PUT /api/server/workers",
    "DELETE /api/server/workers",
];
const UNKNOWN: &str = "that worker is no longer connected";

impl Flow {
    pub(crate) fn crew_told(&self, central: Option<usize>) -> Value {
        let busy = self.store.look(|cards| busy(cards, ""));
        let each = |place: super::Place| {
            let limit = place
                .limit
                .map_or(Value::Null, |limit| figure(limit as u64));
            object(vec![
                ("id", string(&place.id)),
                ("name", string(&place.name)),
                ("limit", limit),
                (
                    "busy",
                    figure(busy.get(&place.id).copied().unwrap_or(0) as u64),
                ),
                ("online", Value::Bool(place.online)),
            ])
        };
        Value::Array(self.places_with(central).into_iter().map(each).collect())
    }
}

impl Board {
    fn crew_shown(&self) -> Value {
        let online = self.flow.crew.online();
        let known = self.flow.crew.known().clone();
        let each = known.into_iter().map(|each| {
            let seen = online.iter().find(|seen| seen.id == each.id);
            let mut told = vec![
                ("id", string(&each.id)),
                ("name", string(&each.name)),
                ("cores", figure(each.cores)),
                ("memory", figure(each.memory)),
                ("limit", figure(each.limit as u64)),
                ("online", Value::Bool(seen.is_some())),
            ];
            if let Some(seen) = seen {
                told.push(("processor", figure(seen.processor)));
                told.push(("used", figure(seen.used)));
            }
            object(told)
        });
        let limit = self.flow.lanes.central();
        let mut central = vec![
            ("id", string(CENTRAL)),
            (
                "limit",
                limit.map_or(Value::Null, |limit| figure(limit as u64)),
            ),
            ("online", Value::Bool(true)),
        ];
        central.extend(self.usage.central());
        let all = std::iter::once(object(central)).chain(each);
        object(vec![
            ("workers", Value::Array(all.collect())),
            ("lanes", self.flow.lanes_told()),
        ])
    }

    fn crew_limited(&self, body: &Value) -> Result<(), Refused> {
        let limit = whole(body, "limit").and_then(|limit| usize::try_from(limit).ok());
        let limit = limit.filter(|limit| *limit <= MOST);
        let why = format!("choose a limit from 1 to {MOST}");
        let limit = limit.ok_or_else(|| refuse(400, &why))?;
        if text(body, "worker") == CENTRAL {
            return self.central_limited((limit > 0).then_some(limit));
        }
        if limit == 0 {
            return Err(refuse(400, &why));
        }
        match self.flow.crew.limited(text(body, "worker"), limit)? {
            true => {
                self.flow.admits();
                Ok(())
            }
            false => Err(refuse(404, UNKNOWN)),
        }
    }

    pub(crate) fn crew_chosen(&self, call: &Call) -> Result<(), Refused> {
        let Some(worker) = call.body.get(CHOSEN).and_then(Value::as_str) else {
            return Ok(());
        };
        let chosen = self.flow.chooses(call.id, worker);
        chosen.map_err(|why| refuse(409, &why))
    }

    pub(crate) fn crew_call(&self, call: &Call) -> Told {
        match call.route {
            "PUT /api/server/workers" => self.crew_limited(&call.body)?,
            "DELETE /api/server/workers" => {
                let gone = self.flow.crew.dismiss(text(&call.body, "worker"))?;
                gone.ok_or_else(|| refuse(404, UNKNOWN))?;
                self.flow.crews();
                self.flow.admits();
            }
            _ => {}
        }
        Ok(self.crew_shown())
    }
}
