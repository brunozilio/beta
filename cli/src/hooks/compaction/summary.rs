pub fn summary(reply: &str) -> Result<String, String> {
    let open =
        |tag: &str| reply.contains(&format!("<{tag}>")) && !reply.contains(&format!("</{tag}>"));
    if open("summary") || (open("analysis") && !reply.contains("<summary>")) {
        return Err("the summary was cut off before its closing tag".to_string());
    }
    let found = extract(reply);
    if found.is_empty() {
        return Err("the model returned an empty summary".to_string());
    }
    Ok(found)
}

fn extract(reply: &str) -> String {
    if let Some(start) = reply.find("<summary>") {
        let body = &reply[start + "<summary>".len()..];
        let end = body.find("</summary>").unwrap_or(body.len());
        return body[..end].trim().to_string();
    }
    let analysis = reply
        .find("<analysis>")
        .and_then(|start| Some((start, start + reply[start..].find("</analysis>")?)));
    match analysis {
        Some((start, end)) => format!("{}{}", &reply[..start], &reply[end + "</analysis>".len()..]),
        None => reply.to_string(),
    }
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests;
