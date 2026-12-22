use super::signin::signin;
use super::{Ask, Preset, Signin, Watching};
use builtin::tools::connector;
use json::Value;

pub(super) type Pairs = Vec<(String, String)>;

const MARK: usize = 4000;

pub(super) fn text(value: &Value, key: &str) -> Result<String, String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(found)) => Ok(found.clone()),
        Some(_) => Err(format!("its `{key}` must be text")),
    }
}

pub(super) fn list<'a>(value: &'a Value, key: &str) -> Result<&'a [Value], String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(found)) => Ok(found),
        Some(_) => Err(format!("its `{key}` must be a list")),
    }
}

pub(super) fn pairs(
    value: &Value,
    key: &str,
    (first, second): (&str, &str),
) -> Result<Pairs, String> {
    let each = |item: &Value| Ok((text(item, first)?, text(item, second)?));
    list(value, key)?.iter().map(each).collect()
}

pub(super) fn fields(value: &Value, key: &str) -> Result<Pairs, String> {
    let Some(found) = value.get(key) else {
        return Ok(Vec::new());
    };
    let found = found
        .as_object()
        .ok_or_else(|| format!("its `{key}` must be an object of texts"))?;
    let each = |(name, given): &(String, Value)| match given {
        Value::String(given) => Ok((name.clone(), given.clone())),
        _ => Err(format!("its `{key}` must be an object of texts")),
    };
    found.iter().map(each).collect()
}

fn named(name: &str) -> bool {
    let plain = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
    !name.is_empty() && name.chars().all(|letter| plain(letter) || letter == '_')
}

fn drawn(mark: &str) -> bool {
    let plain =
        |letter: char| letter.is_ascii_digit() || " .,-MmLlHhVvCcSsQqTtAaZz".contains(letter);
    mark.len() <= MARK && mark.chars().all(plain)
}

pub(super) fn variable(name: &str) -> bool {
    let plain = |letter: char| letter.is_ascii_uppercase() || letter.is_ascii_digit();
    name.chars().all(|letter| plain(letter) || letter == '_')
}

pub(super) fn secure(url: &str) -> bool {
    url.starts_with("https://") && !url.contains(char::is_whitespace)
}

pub(super) fn check(holds: bool, why: &str) -> Result<(), String> {
    if holds { Ok(()) } else { Err(why.to_string()) }
}

fn ask(value: &Value) -> Result<Ask, String> {
    let found = Ask {
        key: text(value, "key")?,
        header: text(value, "header")?,
        title: text(value, "title")?,
        secret: matches!(value.get("secret"), Some(Value::Bool(true))),
    };
    let plain = !found.key.is_empty() && variable(&found.key);
    check(plain, "each of its asks names a variable in capitals")?;
    check(!found.header.is_empty(), "each of its asks has a header")?;
    Ok(found)
}

fn places(preset: &Preset) -> Result<(), String> {
    let fine =
        |(label, url): &(String, String)| !label.is_empty() && (url.is_empty() || secure(url));
    check(
        preset.places.iter().all(fine),
        "each of its places has a label and an https:// address or none",
    )?;
    let asked = preset.places.iter().any(|(_, url)| url.is_empty());
    check(
        !asked || !preset.example.is_empty(),
        "a place without an address needs an example",
    )?;
    let Signin::Mcp(servers) = &preset.signin else {
        return Ok(());
    };
    let served = |place: &str| servers.iter().any(|(api, _)| api == place);
    let fixed = preset.places.iter().filter(|(_, url)| !url.is_empty());
    check(
        fixed.clone().all(|(_, url)| served(url)),
        "each fixed place has its MCP server",
    )
}

fn hosted(preset: &Preset) -> Result<(), String> {
    let Signin::Mcp(servers) = &preset.signin else {
        return Ok(());
    };
    check(
        servers.iter().any(|(api, _)| *api == preset.url),
        "a service with no token has an MCP server for its url",
    )?;
    let sent = [
        &preset.user,
        &preset.header,
        &preset.scheme,
        &preset.browser,
    ];
    let bare = sent.iter().all(|each| each.is_empty())
        && preset.asks.is_empty()
        && preset.headers.is_empty()
        && preset.probes.is_empty();
    check(
        bare,
        "a service with no token only signs in: leave out its user, header, headers, scheme, browser, asks and probes",
    )
}

fn asked(preset: &Preset) -> Result<(), String> {
    let asks = |key: &str| preset.asks.iter().any(|ask| ask.key == key);
    let hidden = |key: &str| preset.asks.iter().any(|ask| ask.key == key && ask.secret);
    check(
        !preset.token.is_empty() && hidden(&preset.token),
        "it asks for its token in a hidden field",
    )?;
    check(
        preset.user.is_empty() || asks(&preset.user),
        "it asks for its user",
    )?;
    let named = preset.headers.iter();
    let named = named.filter_map(|(_, value)| value.strip_prefix('$'));
    check(
        named.into_iter().all(hidden),
        "it asks for every variable its headers send, hidden",
    )
}

fn checked(preset: &Preset) -> Result<(), String> {
    check(
        named(&preset.name),
        "its name is lower-case letters, digits and _",
    )?;
    check(!preset.label.is_empty(), "it has a label")?;
    check(
        drawn(&preset.mark),
        "its mark is the d of one SVG path in a 24 by 24 box, up to 4000 characters",
    )?;
    check(
        preset.url.is_empty() != preset.example.is_empty(),
        "it gives either a fixed url or an example",
    )?;
    check(
        preset.url.is_empty() || secure(&preset.url),
        "its url starts with https://",
    )?;
    check(
        variable(&preset.token) && variable(&preset.user),
        "its token and user are variables in capitals",
    )?;
    check(
        preset.scheme.is_empty() || !preset.user.is_empty(),
        "a signed service names its user",
    )?;
    check(
        preset.browser.is_empty() == preset.site.is_empty(),
        "its browser text and its site come together",
    )?;
    check(
        preset.site.is_empty() || secure(&preset.site),
        "its site starts with https://",
    )?;
    places(preset)?;
    routed(preset)?;
    if preset.hosted() {
        return hosted(preset);
    }
    let probed = preset.probes.iter().all(|(path, _)| path.starts_with('/'));
    check(
        !preset.probes.is_empty() && probed,
        "it has probes, each a path starting with /",
    )?;
    let labelled = matches!(preset.signin, Signin::None) == preset.signin_label.is_empty();
    check(labelled, "a sign-in has a label and only a sign-in")?;
    check(!preset.about.is_empty(), "it says how to call the service")?;
    asked(preset)
}

fn routed(preset: &Preset) -> Result<(), String> {
    check(
        preset.routes.is_empty() || !preset.gateway.is_empty(),
        "its routes come only with a gateway",
    )?;
    let fine = |(prefix, base): &(String, String)| {
        connector::routable(prefix.trim_end_matches('/')) && secure(base)
    };
    check(
        preset.routes.iter().all(fine),
        "each of its routes is a path starting with / sent to an https:// address",
    )
}

fn read(value: &Value) -> Result<Preset, String> {
    let read = |key: &str| text(value, key);
    let asks = list(value, "asks")?.iter().map(ask);
    Ok(Preset {
        name: read("name")?,
        label: read("label")?,
        mark: read("mark")?,
        url: read("url")?,
        example: read("example")?,
        token: read("token")?,
        user: read("user")?,
        header: read("header")?,
        scheme: read("scheme")?,
        headers: fields(value, "headers")?,
        places: pairs(value, "places", ("label", "url"))?,
        site: read("site")?,
        browser: read("browser")?,
        asks: asks.collect::<Result<Vec<Ask>, String>>()?,
        signin: signin(value)?,
        signin_label: read("signin_label")?,
        token_label: read("token_label")?,
        gateway: read("gateway")?,
        routes: fields(value, "routes")?,
        probes: pairs(value, "probes", ("path", "refused"))?,
        about: read("about")?,
    })
}

pub fn preset(value: &Value) -> Result<Preset, String> {
    let found = read(value)?;
    checked(&found)?;
    Ok(found)
}

pub fn watching(value: &Value) -> Result<Watching, String> {
    let read = |key: &str| text(value, key);
    let found = Watching {
        service: read("service")?,
        name: read("name")?,
        label: read("label")?,
        path: read("path")?,
        items: read("items")?,
        key: read("key")?,
        title: read("title")?,
        prompt: read("prompt")?,
    };
    let lower = |name: &str| named(&name.replace('-', "_"));
    check(
        named(&found.service) && lower(&found.name),
        "it names its service and itself in lower case",
    )?;
    check(found.path.starts_with('/'), "its path starts with /")?;
    let given = [
        &found.label,
        &found.items,
        &found.key,
        &found.title,
        &found.prompt,
    ];
    check(
        given.iter().all(|each| !each.trim().is_empty()),
        "it gives its label, items, key, title and the prompt each run starts from",
    )?;
    Ok(found)
}
