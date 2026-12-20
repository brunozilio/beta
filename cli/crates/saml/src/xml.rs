use std::collections::BTreeMap;
use std::sync::Arc;

mod names;
mod reader;

pub use reader::read;

pub const XML: &str = "http://www.w3.org/XML/1998/namespace";
pub const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

pub type Scope = Arc<BTreeMap<String, String>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub prefix: String,
    pub local: String,
    pub space: String,
}

impl Name {
    pub fn written(&self) -> String {
        match self.prefix.as_str() {
            "" => self.local.clone(),
            prefix => format!("{prefix}:{}", self.local),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: Name,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: Name,
    pub attributes: Vec<Attribute>,
    pub scope: Scope,
    pub nodes: Vec<Node>,
}

impl Element {
    pub fn is(&self, space: &str, local: &str) -> bool {
        self.name.space == space && self.name.local == local
    }

    pub fn attribute(&self, local: &str) -> Option<&str> {
        let plain = |each: &&Attribute| each.name.space.is_empty() && each.name.local == local;
        self.attributes
            .iter()
            .find(plain)
            .map(|each| each.value.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.nodes.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    pub fn named<'a>(
        &'a self,
        space: &'a str,
        local: &'a str,
    ) -> impl Iterator<Item = &'a Element> {
        self.elements().filter(move |each| each.is(space, local))
    }

    pub fn only(&self, space: &str, local: &str) -> Result<&Element, String> {
        let mut found = self.elements().filter(|each| each.is(space, local));
        match (found.next(), found.next()) {
            (Some(one), None) => Ok(one),
            (None, _) => Err(format!("{} has no {local}", self.name.local)),
            _ => Err(format!("{} has more than one {local}", self.name.local)),
        }
    }

    pub fn value(&self) -> Result<&str, String> {
        match self.nodes.as_slice() {
            [] => Ok(""),
            [Node::Text(text)] => Ok(text.trim()),
            _ => Err(format!("{} holds more than text", self.name.local)),
        }
    }

    pub fn everything<'a>(&'a self, found: &mut Vec<&'a Element>) {
        found.push(self);
        for each in self.elements() {
            each.everything(found);
        }
    }
}

#[cfg(test)]
mod tests;
