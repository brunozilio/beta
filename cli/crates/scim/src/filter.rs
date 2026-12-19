use crate::users::User;

pub struct Wanted {
    field: String,
    value: String,
}

fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => {
                let pair: Vec<u8> = rest.by_ref().take(2).collect();
                let pair = String::from_utf8(pair).unwrap_or_default();
                u8::from_str_radix(&pair, 16).unwrap_or(b'?')
            }
            plain => plain,
        });
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn read(query: &str) -> Result<Option<Wanted>, String> {
    let mut pairs = query.split('&').filter_map(|each| each.split_once('='));
    let Some((_, given)) = pairs.find(|(name, _)| *name == "filter") else {
        return Ok(None);
    };
    let given = decoded(given);
    let mut words = given.trim().splitn(3, ' ');
    let (field, compared, value) = (words.next(), words.next(), words.next());
    let quoted = value.and_then(|value| value.trim().strip_prefix('"')?.strip_suffix('"'));
    let known = |field: &str| ["username", "externalid", "id"].contains(&field);
    let field = field.unwrap_or_default().to_ascii_lowercase();
    match (compared, quoted) {
        (Some(compared), Some(value))
            if compared.eq_ignore_ascii_case("eq") && known(&field) && !value.contains('"') =>
        {
            Ok(Some(Wanted {
                field,
                value: value.to_string(),
            }))
        }
        _ => Err("only a filter such as userName eq \"ana@acme.com\" is taken".to_string()),
    }
}

impl Wanted {
    pub fn takes(&self, user: &User) -> bool {
        match self.field.as_str() {
            "username" => user.name.eq_ignore_ascii_case(&self.value),
            "externalid" => user.outside == self.value,
            _ => user.id == self.value,
        }
    }
}
