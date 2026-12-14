use super::{Catalog, Preset, preset, watching};

pub fn catalog() -> Catalog {
    let plugged = json::parse(crate::fixtures::PLUGGED).unwrap();
    let mut catalog = Catalog::default();
    let listed = |key: &str| {
        plugged
            .get(key)
            .and_then(json::Value::as_array)
            .unwrap()
            .to_vec()
    };
    for each in listed("connectors") {
        catalog.add(preset(&each).unwrap()).unwrap();
    }
    for each in listed("watches") {
        catalog.watch(watching(&each).unwrap()).unwrap();
    }
    catalog
}

pub fn find(name: &str) -> Option<Preset> {
    catalog().find(name)
}
