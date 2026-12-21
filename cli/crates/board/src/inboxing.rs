use crate::board::Board;
use crate::inbox::{self, Marks};
use crate::machine::now;
use crate::routes::{Call, Told, refuse};
use crate::value::{set, string};
use json::Value;

const MANY: usize = 100;

fn keys(body: &Value) -> Result<Vec<String>, String> {
    let why = format!("send keys as a list of 1 to {MANY} item keys");
    let given = body
        .get("keys")
        .and_then(Value::as_array)
        .unwrap_or_default();
    if given.is_empty() || given.len() > MANY {
        return Err(why);
    }
    given.iter().map(|each| inbox::key(Some(each))).collect()
}

impl Board {
    fn shown_marks(&self, call: &Call, marks: Marks) -> Told {
        let mut shown = marks.value();
        set(&mut shown, "id", string(&call.person.id));
        Ok(shown)
    }

    pub(crate) fn inbox_call(&self, call: &Call) -> Told {
        let data = self.flow.data.as_path();
        let at = now();
        let person = call.person.id.as_str();
        let marks = match call.route {
            "POST /api/inbox/read" => {
                let keys = keys(&call.body).map_err(|why| refuse(400, &why))?;
                inbox::change(data, (person, at), |marks| marks.mark(&keys, at))?
            }
            "POST /api/inbox/snooze" => {
                let key = inbox::key(call.body.get("key")).map_err(|why| refuse(400, &why))?;
                let until = inbox::until(call.body.get("until"), at);
                let until = until.map_err(|why| refuse(400, &why))?;
                inbox::change(data, (person, at), |marks| marks.snooze(&key, until))?
            }
            _ => inbox::of(data, person, at)?,
        };
        self.shown_marks(call, marks)
    }
}

#[cfg(test)]
mod tests;
