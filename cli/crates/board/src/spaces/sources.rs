use super::{Space, shown};
use crate::value::{object, string};
use json::Value;

const ISSUES: &str = "M11.571,11.513H0a5.218,5.218,0,0,0,5.232,5.215h2.13v2.057A5.215,5.215,0,0,0,12.575,24V12.518a1.005,1.005,0,0,0-1.005-1.005zm5.723-5.756H5.736a5.215,5.215,0,0,0,5.215,5.214h2.129v2.058a5.218,5.218,0,0,0,5.215,5.214V6.758a1.001,1.001,0,0,0-1.001-1.001zM23.013,0H11.455a5.215,5.215,0,0,0,5.215,5.215h2.129v2.057A5.215,5.215,0,0,0,24,12.483V1.005A1.001,1.001,0,0,0,23.013,0Z";
const DOCS: &str = "M.87,18.257c-.248.382-.53.875-.763,1.245a.764.764,0,0,0,.255,1.04l4.965,3.054a.764.764,0,0,0,1.058-.26c.199-.332.454-.763.733-1.221,1.967-3.247,3.945-2.853,7.508-1.146l4.957,2.337a.764.764,0,0,0,1.028-.382l2.364-5.346a.764.764,0,0,0-.382-1,599.851,599.851,0,0,1-4.965-2.361C10.911,10.97,5.224,11.185.87,18.257zM23.131,5.743c.249-.405.531-.875.764-1.25a.764.764,0,0,0-.256-1.034L18.675.404a.764.764,0,0,0-1.058.26c-.195.335-.451.763-.734,1.225-1.966,3.246-3.945,2.85-7.508,1.146L4.437.694a.764.764,0,0,0-1.027.382L1.046,6.422a.764.764,0,0,0,.382,1c1.039.49,3.105,1.467,4.965,2.361,6.698,3.246,12.392,3.029,16.738-4.04z";

pub struct Source {
    pub field: &'static str,
    pub name: &'static str,
    mark: &'static str,
}

pub const SOURCES: [Source; 3] = [
    Source {
        field: "jira",
        name: "Jira",
        mark: ISSUES,
    },
    Source {
        field: "confluence",
        name: "Confluence",
        mark: DOCS,
    },
    Source {
        field: "zephyr",
        name: "Zephyr",
        mark: "",
    },
];

pub struct Found {
    pub connected: bool,
    pub spaces: Option<Vec<Space>>,
    pub problem: String,
}

impl Found {
    pub fn of(asked: Option<Result<Vec<Space>, String>>) -> Found {
        let connected = asked.is_some();
        let (spaces, problem) = match asked {
            Some(Ok(spaces)) => (Some(spaces), String::new()),
            Some(Err(why)) => (None, why),
            None => (None, String::new()),
        };
        Found {
            connected,
            spaces,
            problem,
        }
    }
}

pub fn listed(found: [Found; 3]) -> Value {
    let each = |(source, found): (&Source, Found)| {
        object(vec![
            ("field", string(source.field)),
            ("name", string(source.name)),
            ("mark", string(source.mark)),
            ("connected", Value::Bool(found.connected)),
            ("spaces", shown(found.spaces.as_ref())),
            ("problem", string(found.problem)),
        ])
    };
    let all = SOURCES.iter().zip(found).map(each);
    object(vec![("sources", Value::Array(all.collect()))])
}

#[cfg(test)]
mod tests;
