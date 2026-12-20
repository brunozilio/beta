use super::names::{Raw, allowed, blank, goes_on, resolved, unescaped, widened};
use super::{Attribute, Element, Node, Scope, XML, XMLNS};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const DEPTH: usize = 40;
const ELEMENTS: usize = 20_000;
const ATTRIBUTES: usize = 64;
const SCOPED_PER_BYTE: usize = 4;
const ENTRY: usize = 64;

struct Reader<'a> {
    text: &'a str,
    at: usize,
    elements: usize,
    scoped: usize,
    most: usize,
}

pub fn read(text: &str, largest: usize) -> Result<Element, String> {
    if text.len() > largest {
        return Err(format!("the XML has more than {largest} bytes"));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if let Some(odd) = text.chars().find(|each| !allowed(*each)) {
        return Err(format!("the XML has the character {:x}", u32::from(odd)));
    }
    let mut reader = Reader {
        text: &text,
        at: 0,
        elements: 0,
        scoped: 0,
        most: largest.saturating_mul(SCOPED_PER_BYTE),
    };
    reader.declaration()?;
    reader.between()?;
    let scope = BTreeMap::from([("xml".to_string(), XML.to_string())]);
    let root = reader.element(&Arc::new(scope), 0)?;
    reader.between()?;
    match reader.rest() {
        "" => Ok(root),
        _ => Err("the XML goes on after its end".to_string()),
    }
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn take(&mut self, wanted: &str) -> bool {
        let found = self.rest().starts_with(wanted);
        if found {
            self.at += wanted.len();
        }
        found
    }

    fn until(&mut self, mark: &str) -> Result<String, String> {
        let end = self.rest().find(mark);
        let end = end.ok_or_else(|| format!("the XML ends before {mark}"))?;
        let found = self.rest()[..end].to_string();
        self.at += end + mark.len();
        Ok(found)
    }

    fn blanks(&mut self) -> bool {
        let rest = self.rest();
        let width = rest.len() - rest.trim_start_matches(blank).len();
        self.at += width;
        width > 0
    }

    fn declaration(&mut self) -> Result<(), String> {
        if !self.take("<?xml ") {
            return Ok(());
        }
        let said = self.until("?>")?.to_ascii_lowercase().replace('\'', "\"");
        let other = said.contains("encoding") && !said.contains("\"utf-8\"");
        match other {
            true => Err("the XML must be in UTF-8".to_string()),
            false => Ok(()),
        }
    }

    fn comment(&mut self) -> Result<bool, String> {
        if !self.take("<!--") {
            return Ok(false);
        }
        self.until("--")?;
        match self.take(">") {
            true => Ok(true),
            false => Err("the XML has a comment that is not closed".to_string()),
        }
    }

    fn between(&mut self) -> Result<(), String> {
        while self.blanks() || self.comment()? {}
        Ok(())
    }

    fn name(&mut self) -> String {
        let rest = self.rest();
        let end = rest.find(|each| !goes_on(each)).unwrap_or(rest.len());
        let found = rest[..end].to_string();
        self.at += end;
        found
    }

    fn attribute(&mut self) -> Result<Raw, String> {
        let name = self.name();
        self.blanks();
        if name.is_empty() || !self.take("=") {
            return Err("the XML has an attribute without a value".to_string());
        }
        self.blanks();
        let quote = ["\"", "'"].into_iter().find(|quote| self.take(quote));
        let value = self.until(quote.ok_or("the XML has an attribute without quotes")?)?;
        if value.contains('<') {
            return Err("the XML has a < in an attribute".to_string());
        }
        let value = unescaped(&value.replace(['\t', '\n'], " "))?;
        Ok(Raw { name, value })
    }

    fn opened(&mut self) -> Result<(Vec<Raw>, bool), String> {
        let mut raw = Vec::new();
        loop {
            let parted = self.blanks();
            if self.take("/>") {
                return Ok((raw, true));
            }
            if self.take(">") {
                return Ok((raw, false));
            }
            if !parted || raw.len() >= ATTRIBUTES {
                return Err("the XML has a tag that cannot be read".to_string());
            }
            raw.push(self.attribute()?);
        }
    }

    fn widened(&mut self, scope: &Scope, raw: &[Raw]) -> Result<Scope, String> {
        let wider = widened(scope, raw)?;
        if !Arc::ptr_eq(&wider, scope) {
            let each = |(prefix, space): (&String, &String)| prefix.len() + space.len() + ENTRY;
            self.scoped += wider.iter().map(each).sum::<usize>();
        }
        match self.scoped > self.most {
            true => Err("the XML declares its namespaces too many times".to_string()),
            false => Ok(wider),
        }
    }

    fn element(&mut self, scope: &Scope, depth: usize) -> Result<Element, String> {
        self.elements += 1;
        if depth > DEPTH || self.elements > ELEMENTS {
            return Err("the XML is too deep or too large".to_string());
        }
        if !self.take("<") {
            return Err("the XML has no element where one is due".to_string());
        }
        let tag = self.name();
        let (raw, closed) = self.opened()?;
        let scope = self.widened(scope, &raw)?;
        let name = resolved(&tag, &scope, true)?;
        let mut attributes = Vec::new();
        let mut seen = BTreeSet::new();
        for Raw { name, value } in raw {
            let declares = name == "xmlns" || name.starts_with("xmlns:");
            let resolved = match declares {
                true => None,
                false => Some(resolved(&name, &scope, false)?),
            };
            let key = resolved.as_ref().map_or((XMLNS.to_string(), name), |name| {
                (name.space.clone(), name.local.clone())
            });
            if !seen.insert(key) {
                return Err(format!("{tag} has an attribute twice"));
            }
            attributes.extend(resolved.map(|name| Attribute { name, value }));
        }
        let nodes = match closed {
            true => Vec::new(),
            false => self.inside(&tag, &scope, depth)?,
        };
        Ok(Element {
            name,
            attributes,
            scope,
            nodes,
        })
    }

    fn inside(&mut self, tag: &str, scope: &Scope, depth: usize) -> Result<Vec<Node>, String> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        loop {
            let end = self.rest().find('<').ok_or("the XML ends too soon")?;
            let plain = &self.rest()[..end];
            if plain.contains("]]>") {
                return Err("the XML has ]]> in its text".to_string());
            }
            text.push_str(&unescaped(plain)?);
            self.at += end;
            if self.comment()? {
                continue;
            }
            if self.take("<![CDATA[") {
                text.push_str(&self.until("]]>")?);
                continue;
            }
            if self.rest().starts_with("<!") || self.rest().starts_with("<?") {
                return Err("the XML has a declaration or an instruction, which is refused".into());
            }
            if !text.is_empty() {
                nodes.push(Node::Text(std::mem::take(&mut text)));
            }
            if self.take("</") {
                let closes = self.name() == tag;
                self.blanks();
                return match closes && self.take(">") {
                    true => Ok(nodes),
                    false => Err(format!("{tag} is not closed")),
                };
            }
            nodes.push(Node::Element(self.element(scope, depth + 1)?));
        }
    }
}
