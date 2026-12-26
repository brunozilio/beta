use crate::drawing::{OPTIONS, TALL, WIDE, apart, list, named, object, side, string, text};
use json::Value;

pub const TOOL: &str = "Prototype";
pub const DECISIONS: usize = 3;
pub const PICTURE: u64 = 5 * 1024 * 1024;
pub const PATCH: u64 = 1024 * 1024;
pub const CHANGES: &str = "changes.diff";
const SEVERAL: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub name: String,
    pub at: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub name: String,
    pub options: Vec<Way>,
    pub picked: bool,
}

impl Choice {
    pub fn open(&self) -> bool {
        !self.picked && self.options.len() > SEVERAL
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub repository: String,
    pub switch: String,
    pub width: usize,
    pub height: usize,
    pub decisions: Vec<Choice>,
    pub shots: Vec<String>,
    pub patch: String,
}

fn short(value: &Value) -> Result<String, String> {
    let name = named(value)?;
    match name.contains(',') {
        true => Err(format!("{name}: leave the comma out of the name")),
        false => Ok(name),
    }
}

fn way((at, value): (usize, &Value)) -> Result<Way, String> {
    let whole = |value: &Value| value.as_f64().map(|at| at as usize);
    let bare = value
        .as_str()
        .map(|name| object(vec![("name", string(name))]));
    Ok(Way {
        name: short(bare.as_ref().unwrap_or(value))?,
        at: value.get("at").and_then(whole).unwrap_or(at),
    })
}

fn choice(value: &Value) -> Result<Choice, String> {
    let name = short(value)?;
    let given = list(value, "options");
    if given.is_empty() || given.len() > OPTIONS {
        return Err(format!("{name} takes one to {OPTIONS} options"));
    }
    let options: Vec<Way> = given
        .iter()
        .enumerate()
        .map(way)
        .collect::<Result<_, _>>()?;
    apart(options.iter().map(|way| way.name.as_str()))?;
    let mut places: Vec<usize> = options.iter().map(|way| way.at).collect();
    places.sort_unstable();
    if places.iter().enumerate().any(|(at, place)| at != *place) {
        return Err(format!("{name}: number its options from 0, each once"));
    }
    let picked = text(value, "picked").trim();
    let mut choice = Choice {
        picked: !picked.is_empty(),
        name,
        options,
    };
    if choice.picked {
        let own = choice.options.iter().position(|way| way.name == picked);
        let own = own.ok_or_else(|| format!("{picked} is not an option of {}", choice.name))?;
        let way = choice.options.remove(own);
        choice.options.insert(0, way);
    }
    Ok(choice)
}

pub fn decisions(value: &Value) -> Result<Vec<Choice>, String> {
    let given = list(value, "decisions");
    if given.is_empty() || given.len() > DECISIONS {
        return Err(format!("pass one to {DECISIONS} decisions"));
    }
    let found: Vec<Choice> = given.iter().map(choice).collect::<Result<_, _>>()?;
    apart(found.iter().map(|each| each.name.as_str()))?;
    Ok(found)
}

pub fn size(value: &Value) -> Result<(usize, usize), String> {
    Ok((side(value, "width", WIDE)?, side(value, "height", TALL)?))
}

fn plain(name: &str) -> bool {
    let simple = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    !name.is_empty() && !name.starts_with('.') && name.bytes().all(simple)
}

pub fn mixes(decisions: &[Choice]) -> Vec<Vec<usize>> {
    decisions.iter().fold(vec![Vec::new()], |mixes, each| {
        let grown = |mix: &Vec<usize>| {
            let mix = mix.clone();
            (0..each.options.len()).map(move |at| [&mix[..], &[at]].concat())
        };
        mixes.iter().flat_map(grown).collect()
    })
}

pub fn address(decisions: &[Choice], mix: &[usize]) -> String {
    let each = decisions.iter().zip(mix).filter_map(|(each, pick)| {
        let way = each.options.get(*pick)?;
        Some(format!("{}:{}", each.name, way.at))
    });
    each.collect::<Vec<_>>().join(",")
}

pub fn told(decisions: &[Choice], mix: &[usize]) -> String {
    let each = decisions.iter().zip(mix).filter_map(|(each, pick)| {
        let way = each.options.get(*pick)?;
        Some(format!("{}: {}", each.name, way.name))
    });
    each.collect::<Vec<_>>().join(", ")
}

fn encoded(text: &str) -> String {
    let each = |byte: u8| match byte {
        b'-' | b'_' | b'.' | b':' | b',' => char::from(byte).to_string(),
        _ if byte.is_ascii_alphanumeric() => char::from(byte).to_string(),
        _ => format!("%{byte:02X}"),
    };
    text.bytes().map(each).collect()
}

pub fn opened(path: &str, (switch, address): (&str, &str)) -> String {
    let (page, fragment) = match path.split_once('#') {
        Some((page, fragment)) => (page, format!("#{fragment}")),
        None => (path, String::new()),
    };
    let joint = if page.contains('?') { '&' } else { '?' };
    format!("{page}{joint}{switch}={}{fragment}", encoded(address))
}

impl Shown {
    pub fn read(value: &Value) -> Result<Shown, String> {
        let (width, height) = size(value)?;
        let files = list(value, "shots").iter();
        let shown = Shown {
            repository: text(value, "repository").to_string(),
            switch: text(value, "switch").to_string(),
            width,
            height,
            decisions: decisions(value)?,
            shots: files
                .map(|file| file.as_str().unwrap_or("").to_string())
                .collect(),
            patch: text(value, "patch").to_string(),
        };
        let named = shown.shots.iter().all(|name| plain(name));
        let whole = shown.shots.len() == mixes(&shown.decisions).len();
        match whole && named && plain(&shown.patch) && plain(&shown.switch) {
            true => Ok(shown),
            false => Err("a prototype needs one picture for each mix, and its patch".to_string()),
        }
    }

    pub fn shot(&self, picks: &[usize]) -> Option<&str> {
        let at = mixes(&self.decisions).iter().position(|mix| mix == picks)?;
        self.shots.get(at).map(String::as_str)
    }

    pub fn value(&self) -> Value {
        let number = |size: usize| Value::Number(size as f64);
        let way = |way: &Way| object(vec![("name", string(&way.name)), ("at", number(way.at))]);
        let decision = |each: &Choice| {
            let picked = each.options.first().filter(|_| each.picked);
            object(vec![
                ("name", string(&each.name)),
                (
                    "options",
                    Value::Array(each.options.iter().map(way).collect()),
                ),
                ("picked", string(picked.map_or("", |way| &way.name))),
            ])
        };
        object(vec![
            ("repository", string(&self.repository)),
            ("switch", string(&self.switch)),
            ("width", number(self.width)),
            ("height", number(self.height)),
            (
                "decisions",
                Value::Array(self.decisions.iter().map(decision).collect()),
            ),
            (
                "shots",
                Value::Array(self.shots.iter().map(|name| string(name)).collect()),
            ),
            ("patch", string(&self.patch)),
        ])
    }
}

#[cfg(test)]
mod tests;
