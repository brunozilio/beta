use super::found::{Found, Kind};
use super::literal::{bound_path, call_path, extended, host, literals};

const CLIENTS: [&str; 30] = [
    "restTemplate",
    "RestTemplate",
    "restClient",
    "webClient",
    "WebClient",
    ".uri(",
    "ForObject(",
    "ForEntity(",
    ".exchange(",
    "HttpClient",
    "Async(",
    "fetch(",
    "axios",
    "http.get",
    "http.post",
    "http.put",
    "http.delete",
    "http.patch",
    "requests.",
    "httpx.",
    "session.",
    "client.",
    "Client.",
    "http.Get(",
    "http.Post(",
    "http.NewRequest",
    "reqwest",
    "ky.",
    "got(",
    "superagent",
];
const VERBS: [(&str, &str); 4] = [
    ("delete", "DELETE"),
    ("patch", "PATCH"),
    ("put", "PUT"),
    ("post", "POST"),
];
const SUFFIXES: [&str; 8] = [
    "_BASE_URL",
    "_URL",
    "_URI",
    "_HOST",
    "_ENDPOINT",
    "_ADDRESS",
    "_API",
    "_ADDR",
];

fn method(code: &str) -> &'static str {
    let lower = code.to_ascii_lowercase();
    let named = VERBS.iter().find(|(verb, _)| {
        lower.contains(&format!(".{verb}"))
            || lower.contains(&format!("{verb}for"))
            || lower.contains(&format!("{verb}async"))
            || lower.contains(&format!("\"{verb}\""))
            || lower.contains(&format!("'{verb}'"))
            || lower.contains(&format!("method{verb}"))
    });
    match named {
        Some((_, upper)) => upper,
        None if lower.contains("get") || lower.contains("fetch(") => "GET",
        None => "ANY",
    }
}

const BINDINGS: [&str; 6] = ["url", "uri", "path", "endpoint", "route", "resource"];

type Binding = (String, String);

fn bound(code: &str) -> Option<Binding> {
    let at = code.match_indices('=').map(|(at, _)| at).find(|at| {
        let next = code[at + 1..].chars().next();
        let before = code[..*at].chars().next_back();
        !matches!(next, Some('=' | '>')) && !matches!(before, Some('=' | '!' | '<' | '>'))
    })?;
    let left = code[..at].trim_end().trim_end_matches(':').trim_end();
    let name: String = left
        .rsplit(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .next()?
        .to_string();
    let lower = name.to_ascii_lowercase();
    if name.is_empty() || !BINDINGS.iter().any(|hint| lower.contains(hint)) {
        return None;
    }
    let right = &code[at + 1..];
    let path = literals(right)
        .into_iter()
        .find_map(|raw| bound_path(&raw).map(|path| extended(right, &raw, path)))?;
    Some((name, path))
}

fn used(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + name.len()..].chars().next();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$');
        !word(before) && !word(after)
    })
}

fn calls(code: &str, line: usize, bindings: &[Binding], found: &mut Vec<Found>) {
    let client = CLIENTS.iter().any(|client| code.contains(client));
    let mut paths: Vec<String> = literals(code)
        .into_iter()
        .filter_map(|raw| {
            let path = extended(code, &raw, call_path(&raw)?);
            let based = raw.starts_with("${") || raw.starts_with('{');
            (based || client).then_some(path)
        })
        .collect();
    if client && paths.is_empty() {
        paths.extend(
            bindings
                .iter()
                .filter(|(name, _)| used(code, name))
                .map(|(_, path)| path.clone()),
        );
    }
    for path in paths {
        found.push(Found::new(Kind::Calls, method(code), path, line));
    }
}

fn variable(word: &str) -> Option<String> {
    let suffix = SUFFIXES.iter().find(|suffix| word.ends_with(*suffix))?;
    let stem = &word[..word.len() - suffix.len()];
    let upper = stem
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    (upper && stem.len() > 1).then(|| stem.to_ascii_lowercase())
}

fn addresses(code: &str, line: usize, found: &mut Vec<Found>) {
    let words = code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    let mut named: Vec<String> = words.filter_map(variable).collect();
    named.extend(literals(code).iter().filter_map(|raw| host(raw)));
    named.extend(code.split_whitespace().filter_map(host));
    named.dedup();
    for name in named {
        found.push(Found::new(Kind::Address, "", name, line));
    }
}

fn comment(code: &str) -> bool {
    code.starts_with("//") || code.starts_with('#') || code.starts_with('*')
}

pub fn scan(text: &str, code_file: bool) -> Vec<Found> {
    let bindings: Vec<Binding> = match code_file {
        true => text
            .lines()
            .map(str::trim)
            .filter(|code| !comment(code))
            .filter_map(bound)
            .collect(),
        false => Vec::new(),
    };
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        if comment(code) {
            continue;
        }
        if code_file {
            calls(code, index + 1, &bindings, &mut found);
        }
        addresses(code, index + 1, &mut found);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(text: &str, code: bool) -> Vec<(Kind, &'static str, String)> {
        scan(text, code)
            .into_iter()
            .map(|found| (found.kind, found.method, found.name))
            .collect()
    }

    #[test]
    fn client_calls_in_every_stack_give_their_path_and_method() {
        let text = "restTemplate.getForObject(\"/customers/{id}\", Customer.class, id);\nawait http.PostAsJsonAsync(\"/invoices\", invoice);\nconst res = await fetch(`${API_URL}/orders/${id}`);\naxios.delete('/carts/' + id)\nresp = requests.put(f\"{base_url}/stock/{sku}\")\nreq, _ := http.NewRequest(\"PATCH\", baseURL+\"/payments/\"+id, body)\nlet res = client.post(\"/refunds\").json(&body).send().await?;\nlog.info(\"/not/a/call\");\n";
        assert_eq!(
            seen(text, true),
            vec![
                (Kind::Calls, "GET", "/customers/*".into()),
                (Kind::Calls, "POST", "/invoices".into()),
                (Kind::Calls, "GET", "/orders/*".into()),
                (Kind::Address, "", "api".into()),
                (Kind::Calls, "DELETE", "/carts/*".into()),
                (Kind::Calls, "PUT", "/stock/*".into()),
                (Kind::Calls, "PATCH", "/payments/*".into()),
                (Kind::Calls, "POST", "/refunds".into()),
            ]
        );
    }

    #[test]
    fn a_path_kept_in_a_variable_counts_where_a_client_uses_it() {
        let java = "private static final String CUSTOMERS_PATH = \"/customers\";\nString url = baseUrl + \"/customers/\" + id;\nCustomer found = restTemplate.getForObject(url, Customer.class);\nrestTemplate.postForObject(CUSTOMERS_PATH, body, Customer.class);\nString urlencoded = x;\n";
        let go = "url := fmt.Sprintf(\"%s/payments/%s\", base, id)\nresp, err := http.Get(url)\nif url == \"\" {}\n";
        assert_eq!(
            seen(java, true),
            vec![
                (Kind::Calls, "GET", "/customers/*".into()),
                (Kind::Calls, "POST", "/customers".into()),
            ]
        );
        assert_eq!(
            seen(go, true),
            vec![(Kind::Calls, "GET", "/payments/*".into())]
        );
    }

    #[test]
    fn variables_and_addresses_name_the_service_they_reach() {
        let text = "ORDERS_SERVICE_URL=http://orders-service:8080\n  billing:\n    base-url: https://billing.internal/api\n# PAYMENTS_URL=x\nconst api = process.env.CUSTOMERS_API;\n";
        assert_eq!(
            seen(text, false),
            vec![
                (Kind::Address, "", "orders_service".into()),
                (Kind::Address, "", "orders-service".into()),
                (Kind::Address, "", "billing.internal".into()),
                (Kind::Address, "", "customers".into()),
            ]
        );
    }
}
