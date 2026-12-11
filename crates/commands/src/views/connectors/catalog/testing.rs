use super::{Catalog, Preset};

pub fn catalog() -> Catalog {
    Catalog::known()
}

pub fn find(name: &str) -> Option<Preset> {
    catalog().find(name)
}
