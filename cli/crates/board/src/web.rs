pub fn encoded(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte);
    let each = |byte: u8| match plain(byte) {
        true => char::from(byte).to_string(),
        false => format!("%{byte:02X}"),
    };
    text.bytes().map(each).collect()
}

fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let pair = after.get(..2).and_then(|two| std::str::from_utf8(two).ok());
        let byte = pair.and_then(|two| u8::from_str_radix(two, 16).ok());
        match (first, byte) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = &after[2..];
                continue;
            }
            (b'+', _) => bytes.push(b' '),
            (plain, _) => bytes.push(*plain),
        }
        rest = after;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn asked(query: &str, name: &str) -> Option<String> {
    let pairs = query
        .split('&')
        .map(|each| each.split_once('=').unwrap_or((each, "")));
    let mut named = pairs.filter(|(each, _)| *each == name);
    named.next().map(|(_, value)| decoded(value))
}

pub fn origin(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return String::new();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    format!("{scheme}://{host}")
}

pub fn host(url: &str) -> String {
    let origin = origin(url);
    let host = origin.split_once("://").map_or("", |(_, host)| host);
    host.to_string()
}

#[cfg(test)]
mod tests;
