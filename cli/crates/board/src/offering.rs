use crate::board::{Asked, Board};
use crate::catalog::{self, Effect, Field, Group, Kind, Place, Tool};
use crate::people::Person;
use crate::routes::Refused;
use crate::value::{object, said, set, string, text};
use crate::web::encoded;
use json::Value;

mod own;
mod rest;
mod shapes;

const LONGEST: usize = 60_000;
const PAGE: usize = 30_000;
const CARDS: &str = "/api/cards";
const VIA: &str = "mcp";
const CREATE: &str = "create_task";
const DIFF: &str = "get_diff";
const PAGED: Field = Field {
    name: "page",
    kind: Kind::Whole,
    place: Place::Query,
    needed: false,
    about: "Which page of the diff, from 1",
};

pub struct Scope {
    pub groups: Vec<Group>,
    pub squad: Option<String>,
    pub address: String,
    pub client: String,
}

impl Scope {
    fn grants(&self, group: Group) -> bool {
        self.groups.contains(&group)
    }

    fn reaches(&self, route: &str) -> bool {
        self.squad.is_none() || route.contains(CARDS)
    }
}

fn hints(effect: Effect) -> Value {
    object(vec![
        ("readOnlyHint", Value::Bool(effect == Effect::Reads)),
        ("destructiveHint", Value::Bool(effect == Effect::Destroys)),
        ("openWorldHint", Value::Bool(false)),
    ])
}

fn fields_of(tool: &Tool) -> Vec<Field> {
    let mut fields = tool.fields.to_vec();
    if tool.name == DIFF {
        fields.push(PAGED);
    }
    fields
}

fn listed(tool: &Tool) -> Value {
    object(vec![
        ("name", string(tool.name)),
        ("description", string(tool.about)),
        ("inputSchema", catalog::schema(&fields_of(tool))),
        ("annotations", hints(tool.effect)),
    ])
}

fn checked(fields: &[Field], given: &Value) -> Result<(), String> {
    let entries = given.as_object().unwrap_or_default();
    for (name, value) in entries {
        let field = fields.iter().find(|field| field.name == name);
        let field = field.ok_or_else(|| format!("{name} is not a field of this tool"))?;
        let told = field.kind.fits(value);
        told.map_err(|why| format!("{name}: {why}"))?;
    }
    let missing = fields
        .iter()
        .find(|field| field.needed && given.get(field.name).is_none());
    missing.map_or(Ok(()), |field| Err(format!("give {}", field.name)))
}

fn cut(told: Value) -> Value {
    let whole = told.to_json();
    if whole.len() <= LONGEST {
        return told;
    }
    object(vec![
        ("cut", Value::Bool(true)),
        (
            "note",
            string("this answer was too long; ask for less of it"),
        ),
        ("start", string(crate::value::cut(&whole, PAGE))),
    ])
}

fn paged(mut told: Value, page: usize) -> Value {
    let diff = text(&told, "diff").to_string();
    let count = diff.chars().count().div_ceil(PAGE).max(1);
    let at = page.clamp(1, count);
    let piece: String = diff.chars().skip((at - 1) * PAGE).take(PAGE).collect();
    set(&mut told, "diff", string(piece));
    set(&mut told, "map", Value::Null);
    set(&mut told, "page", crate::value::figure(at as u64));
    set(&mut told, "pages", crate::value::figure(count as u64));
    told
}

impl Board {
    fn offers(&self, person: &Person, scope: &Scope, (route, tool): (&str, &Tool)) -> bool {
        scope.grants(tool.group) && scope.reaches(route) && person.may(route)
    }

    fn routed_tools<'a>(
        &'a self,
        person: &'a Person,
        scope: &'a Scope,
    ) -> impl Iterator<Item = &'static Tool> + 'a {
        let offered = catalog::tools().filter(|found| self.offers(person, scope, *found));
        offered.map(|(_, tool)| tool)
    }

    pub fn tools(&self, person: &Person, scope: &Scope) -> Vec<Value> {
        let own = own::ALL.iter().chain(&rest::ALL);
        let own = own.filter(|tool| own::offered(tool, person, scope));
        let routed = self
            .routed_tools(person, scope)
            .filter(|tool| rest::main(tool));
        own.chain(routed).map(listed).collect()
    }

    pub(crate) fn changing(
        &self,
        person: &Person,
        scope: &Scope,
        fits: fn(&Tool) -> bool,
    ) -> Vec<Value> {
        let tools = self.routed_tools(person, scope);
        tools.filter(|tool| fits(tool)).map(listed).collect()
    }

    pub fn used(
        &self,
        person: &Person,
        scope: &Scope,
        (name, given): (&str, &Value),
    ) -> Result<Value, String> {
        let mut own = own::ALL.iter().chain(&rest::ALL);
        let Some(tool) = own.find(|tool| tool.name == name) else {
            return self.acted(person, scope, (name, given));
        };
        if !own::offered(tool, person, scope) {
            return Err(format!("{name} was not allowed for this connection"));
        }
        checked(tool.fields, given)?;
        let nothing = object(Vec::new());
        let inner = given.get("arguments").unwrap_or(&nothing);
        match name {
            rest::FIND => Ok(self.found(person, scope, given)),
            rest::READ | rest::RUN => {
                let wanted = text(given, "name");
                let reads = catalog::named(wanted).map(|(_, tool)| tool.effect == Effect::Reads);
                if reads == Some(name == rest::RUN) {
                    let other = if name == rest::RUN {
                        rest::READ
                    } else {
                        rest::RUN
                    };
                    return Err(format!("use {other} for {wanted}"));
                }
                self.acted(person, scope, (wanted, inner))
            }
            _ => self.own_tool(person, scope, (name, given)).map(cut),
        }
    }

    fn acted(
        &self,
        person: &Person,
        scope: &Scope,
        (name, given): (&str, &Value),
    ) -> Result<Value, String> {
        let found = catalog::named(name).ok_or_else(|| format!("there is no tool {name}"))?;
        if !self.offers(person, scope, found) {
            return Err(format!("{name} was not allowed for this connection"));
        }
        checked(&fields_of(found.1), given)?;
        self.routed(person, scope, (found, given)).map(cut)
    }

    fn routed(
        &self,
        person: &Person,
        scope: &Scope,
        ((route, tool), given): ((&str, &Tool), &Value),
    ) -> Result<Value, String> {
        let (method, path) = route.split_once(' ').unwrap_or(("GET", route));
        let id = text(given, "id");
        let mut path = path.to_string();
        if path.contains(":id") {
            self.within_squad(scope, id)?;
            path = path.replace(":id", &encoded(id));
        }
        let of = |place: Place| {
            let fields = tool.fields.iter().filter(move |field| field.place == place);
            fields.filter_map(|field| Some((field.name, given.get(field.name)?.clone())))
        };
        let language = Some(self.people.language(&person.id));
        let language = language.filter(|language| !language.is_empty());
        let query = of(Place::Query)
            .chain(language.map(|language| ("language", string(language))))
            .map(|(name, value)| format!("{name}={}", encoded(&said(Some(&value)))));
        let mut body = object(of(Place::Body).collect());
        if let Some(squad) = scope.squad.as_ref().filter(|_| tool.name == CREATE) {
            set(&mut body, "project", string(squad));
        }
        if tool.name == CREATE && text(given, "title").trim().is_empty() {
            set(&mut body, "title", string(text(given, "description")));
            set(&mut body, "description", string(""));
        }
        let body = body.to_json();
        let asked = Asked {
            method,
            path: &path,
            query: &query.collect::<Vec<_>>().join("&"),
            body: body.as_bytes(),
        };
        let about = vec![("via", VIA.to_string()), ("client", scope.client.clone())];
        let told = self.told(&asked, person, about);
        let told = told.map_err(|Refused(_, why)| why)?;
        let page = given.get("page").and_then(Value::as_f64).unwrap_or(1.0);
        Ok(match tool.name {
            DIFF => paged(told, page as usize),
            _ if shapes::is_task(&told) => shapes::brief(&told),
            _ => told,
        })
    }

    fn within_squad(&self, scope: &Scope, id: &str) -> Result<(), String> {
        let Some(squad) = &scope.squad else {
            return Ok(());
        };
        let card = self.flow.store.get(id);
        let inside = card.is_some_and(|card| card.is("project", squad));
        inside
            .then_some(())
            .ok_or_else(|| "no such task".to_string())
    }
}

#[cfg(test)]
mod tests;
