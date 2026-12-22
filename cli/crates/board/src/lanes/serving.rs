use super::{LANES, MOST};
use crate::board::Board;
use crate::routes::{Call, Refused, Told, refuse};
use crate::value::{object, text, whole};
use json::Value;

const UNKNOWN: &str = "choose which limit to change: planning or working";

fn asked(body: &Value) -> Result<(&'static str, Option<usize>), String> {
    let lane = LANES.into_iter().find(|lane| *lane == text(body, "lane"));
    let lane = lane.ok_or(UNKNOWN)?;
    let limit = whole(body, "limit").and_then(|limit| usize::try_from(limit).ok());
    let limit = limit.filter(|limit| *limit <= MOST);
    let limit = limit.ok_or_else(|| format!("choose a limit from 1 to {MOST}, or 0 for none"))?;
    Ok((lane, (limit > 0).then_some(limit)))
}

impl Board {
    pub fn pause(&self, on: bool) {
        self.flow.lanes.pause(on);
        self.flow.admits();
    }

    fn limited(&self, body: &Value) -> Result<(), Refused> {
        let (lane, limit) = asked(body).map_err(|why| refuse(400, &why))?;
        let lanes = &self.flow.lanes;
        let mut held = lanes.held();
        let mut limits = held.limits;
        limits.set(lane, limit);
        limits.save(&lanes.data)?;
        held.limits = limits;
        drop(held);
        self.flow.admits();
        Ok(())
    }

    pub(crate) fn server_call(&self, call: &Call) -> Told {
        if call.route.starts_with("PUT ") {
            self.limited(&call.body)?;
        }
        Ok(object(vec![("lanes", self.flow.lanes_told())]))
    }
}
