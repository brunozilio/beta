use super::{LANES, Limits, MOST};
use crate::board::Board;
use crate::crew::ROUTES;
use crate::routes::{Call, Refused, Told, refuse};
use crate::value::{object, text, whole};
use json::Value;

const UNSAID: &str = "say whether tasks resume by themselves: true or false";
const UNPAUSED: &str = "say whether the queue is paused: true or false";
const UNNAMED: &str = "choose which queue to pause: planning, working or review";
const UNKNOWN: &str = "choose which limit to change: planning, working or review";

fn asked(body: &Value) -> Result<(&'static str, Option<usize>), String> {
    let lane = LANES.into_iter().find(|lane| *lane == text(body, "lane"));
    let lane = lane.ok_or(UNKNOWN)?;
    let limit = whole(body, "limit").and_then(|limit| usize::try_from(limit).ok());
    let limit = limit.filter(|limit| *limit <= MOST);
    let limit = limit.ok_or_else(|| format!("choose a limit from 1 to {MOST}, or 0 for none"))?;
    Ok((lane, (limit > 0).then_some(limit)))
}

impl Board {
    fn limited(&self, body: &Value) -> Result<(), Refused> {
        let (lane, limit) = asked(body).map_err(|why| refuse(400, &why))?;
        self.keeps(|limits| limits.set(lane, limit))
    }

    pub(crate) fn central_limited(&self, limit: Option<usize>) -> Result<(), Refused> {
        self.keeps(|limits| limits.set_central(limit))
    }

    fn paused(&self, body: &Value) -> Result<(), Refused> {
        let Some(Value::Bool(on)) = body.get("paused") else {
            return Err(refuse(400, UNPAUSED));
        };
        let lane = LANES.into_iter().find(|lane| *lane == text(body, "lane"));
        let lane = lane.ok_or_else(|| refuse(400, UNNAMED))?;
        self.keeps(|limits| limits.pause(lane, *on))
    }

    fn keeps(&self, change: impl FnOnce(&mut Limits)) -> Result<(), Refused> {
        let lanes = &self.flow.lanes;
        let mut held = lanes.held();
        let mut limits = held.limits;
        change(&mut limits);
        limits.save(&lanes.data)?;
        held.limits = limits;
        drop(held);
        self.flow.admits();
        Ok(())
    }

    pub(crate) fn server_call(&self, call: &Call) -> Told {
        match call.route {
            route if route.contains("/api/server/upd") || route.contains("/version") => {
                return self.update_call(call);
            }
            route if ROUTES.contains(&route) => return self.crew_call(call),
            "PUT /api/server" => self.limited(&call.body)?,
            "PUT /api/server/queue" => self.paused(&call.body)?,
            "PUT /api/server/restart" => {
                let Some(Value::Bool(on)) = call.body.get("resume") else {
                    return Err(refuse(400, UNSAID));
                };
                self.flow.keep_resuming(*on)?;
            }
            _ => {}
        }
        Ok(object(vec![
            ("lanes", self.flow.lanes_told()),
            ("resume", Value::Bool(self.flow.resumes())),
        ]))
    }
}
