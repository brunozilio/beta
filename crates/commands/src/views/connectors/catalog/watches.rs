use sys::tr;

pub struct Watching {
    pub service: &'static str,
    pub name: &'static str,
    pub label: fn() -> &'static str,
    pub path: &'static str,
    pub items: &'static str,
    pub key: &'static str,
    pub title: &'static str,
}

pub const WATCHES: [Watching; 1] = [Watching {
    service: "datadog",
    name: "datadog-sre",
    label: || tr!("Datadog alerts, each investigated by the sre agent"),
    path: "/api/v1/monitor/search?query=status%3Aalert&per_page=100",
    items: "monitors",
    key: "id",
    title: "name",
}];

pub fn watching(service: &str) -> Option<&'static Watching> {
    WATCHES.iter().find(|each| each.service == service)
}
