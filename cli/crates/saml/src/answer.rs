use crate::instant;
use crate::spaces::{ASSERTION, PROTOCOL};
use crate::xml::Element;

const SKEW_MS: i64 = 120_000;
const LONGEST: usize = 256;
const SUCCESS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
const BEARER: &str = "urn:oasis:names:tc:SAML:2.0:cm:bearer";
const TRANSIENT: &str = "urn:oasis:names:tc:SAML:2.0:nameid-format:transient";
const GROUPS: [&str; 4] = [
    "groups",
    "http://schemas.microsoft.com/ws/2008/06/identity/claims/groups",
    "http://schemas.xmlsoap.org/claims/Group",
    "memberOf",
];
const NAMES: [&str; 4] = [
    "email",
    "mail",
    "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress",
    "urn:oid:0.9.2342.19200300.100.1.3",
];

pub struct Expected<'a> {
    pub provider: &'a str,
    pub audience: &'a str,
    pub address: &'a str,
    pub request: &'a str,
    pub groups: Option<&'a str>,
    pub now: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub groups: Vec<String>,
    pub assertion: String,
    pub until: i64,
    pub session: Option<i64>,
}

fn time(element: &Element, name: &str) -> Result<Option<i64>, String> {
    let given = element.attribute(name);
    let read = given.map(|text| instant::read(text).ok_or(format!("its {name} is not a time")));
    read.transpose()
}

fn same(element: &Element, name: &str, wanted: &str) -> Result<(), String> {
    match element.attribute(name) {
        Some(found) if found == wanted => Ok(()),
        Some(_) => Err(format!("its {name} is for something else")),
        None => Err(format!("it has no {name}")),
    }
}

fn status(response: &Element) -> Result<(), String> {
    let code = response
        .only(PROTOCOL, "Status")?
        .only(PROTOCOL, "StatusCode")?;
    if code.attribute("Value") == Some(SUCCESS) {
        return Ok(());
    }
    let deeper = code.elements().next().unwrap_or(code);
    let said = deeper.attribute("Value").unwrap_or_default();
    Err(format!(
        "the identity provider did not finish the sign-in: {said}"
    ))
}

impl Expected<'_> {
    pub fn response(&self, response: &Element) -> Result<(), String> {
        if !response.is(PROTOCOL, "Response") {
            return Err("it is not a SAML response".to_string());
        }
        same(response, "Version", "2.0")?;
        if response.attribute("Destination").is_some() {
            same(response, "Destination", self.address)?;
        }
        same(response, "InResponseTo", self.request)?;
        for issuer in response.named(ASSERTION, "Issuer") {
            self.issued(issuer)?;
        }
        status(response)
    }

    fn issued(&self, issuer: &Element) -> Result<(), String> {
        match issuer.value()? == self.provider {
            true => Ok(()),
            false => Err("it comes from another identity provider".to_string()),
        }
    }

    fn during(&self, element: &Element) -> Result<Option<i64>, String> {
        let clock = "; check the clocks of this server and of the identity provider";
        if time(element, "NotBefore")?.is_some_and(|from| from > self.now + SKEW_MS) {
            return Err(format!("it is not valid yet{clock}"));
        }
        let until = time(element, "NotOnOrAfter")?;
        if until.is_some_and(|until| until + SKEW_MS <= self.now) {
            return Err(format!("it has expired{clock}"));
        }
        Ok(until)
    }

    fn confirmed(&self, subject: &Element) -> Result<i64, String> {
        let bearers = subject.named(ASSERTION, "SubjectConfirmation");
        let bearers = bearers.filter(|each| each.attribute("Method") == Some(BEARER));
        let mut problem = "it is not a bearer assertion".to_string();
        for bearer in bearers {
            match self.delivered(bearer) {
                Ok(until) => return Ok(until),
                Err(why) => problem = why,
            }
        }
        Err(problem)
    }

    fn delivered(&self, bearer: &Element) -> Result<i64, String> {
        let data = bearer.only(ASSERTION, "SubjectConfirmationData")?;
        same(data, "Recipient", self.address)?;
        same(data, "InResponseTo", self.request)?;
        let until = self.during(data)?;
        until.ok_or_else(|| "its subject has no NotOnOrAfter".to_string())
    }

    fn meant(&self, conditions: &Element) -> Result<(), String> {
        let restrictions: Vec<&Element> =
            conditions.named(ASSERTION, "AudienceRestriction").collect();
        let named = |restriction: &&Element| {
            let mut audiences = restriction.named(ASSERTION, "Audience");
            audiences.any(|each| each.value() == Ok(self.audience))
        };
        match !restrictions.is_empty() && restrictions.iter().all(named) {
            true => Ok(()),
            false => Err(format!(
                "it is meant for another application; its audience must be {}",
                self.audience
            )),
        }
    }

    pub fn person(&self, assertion: &Element) -> Result<Person, String> {
        same(assertion, "Version", "2.0")?;
        self.issued(assertion.only(ASSERTION, "Issuer")?)?;
        let subject = assertion.only(ASSERTION, "Subject")?;
        let until = self.confirmed(subject)?;
        let conditions = assertion.only(ASSERTION, "Conditions")?;
        self.during(conditions)?;
        self.meant(conditions)?;
        let mut sessions = assertion.named(ASSERTION, "AuthnStatement").peekable();
        if sessions.peek().is_none() {
            return Err("it does not say the person signed in".to_string());
        }
        let mut session = None;
        for each in sessions {
            let end = time(each, "SessionNotOnOrAfter")?;
            session = end
                .map(|end| session.map_or(end, |known: i64| known.min(end)))
                .or(session);
        }
        if session.is_some_and(|end| end <= self.now) {
            return Err("its session has ended".to_string());
        }
        let given = Given::read(assertion);
        let (id, name) = named(subject.only(ASSERTION, "NameID")?, &given)?;
        Ok(Person {
            id,
            name,
            groups: given.groups(self.groups),
            assertion: assertion.attribute("ID").unwrap_or_default().to_string(),
            until: until + SKEW_MS,
            session,
        })
    }
}

fn sayable(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST && !text.chars().any(char::is_control)
}

fn named(subject: &Element, given: &Given) -> Result<(String, String), String> {
    let id = subject.value()?.to_string();
    let name = NAMES.iter().find_map(|name| given.one(name));
    let id = match subject.attribute("Format") {
        Some(TRANSIENT) => name.clone().ok_or(
            "the person's id changes at every sign-in; send a persistent NameID, or an email attribute",
        )?,
        _ => id,
    };
    if !sayable(&id) {
        return Err("it names nobody".to_string());
    }
    Ok((id.clone(), name.unwrap_or(id)))
}

struct Given(Vec<(String, Vec<String>)>);

impl Given {
    fn read(assertion: &Element) -> Given {
        let mut found = Vec::new();
        for statement in assertion.named(ASSERTION, "AttributeStatement") {
            for each in statement.named(ASSERTION, "Attribute") {
                let name = each.attribute("Name").unwrap_or_default().to_string();
                let values = each.named(ASSERTION, "AttributeValue");
                let values = values.filter_map(|value| value.value().ok().map(str::to_string));
                found.push((name, values.collect()));
            }
        }
        Given(found)
    }

    fn all(&self, name: &str) -> Vec<String> {
        let same = self.0.iter().filter(|(each, _)| each == name);
        same.flat_map(|(_, values)| values.clone()).collect()
    }

    fn one(&self, name: &str) -> Option<String> {
        self.all(name).into_iter().find(|value| sayable(value))
    }

    fn groups(&self, chosen: Option<&str>) -> Vec<String> {
        let names = chosen.map_or(GROUPS.to_vec(), |name| vec![name]);
        let mut found = names.into_iter().map(|name| self.all(name));
        found.find(|all| !all.is_empty()).unwrap_or_default()
    }
}
