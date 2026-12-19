use super::found::{Found, Kind};
use super::literal::{channel, literals};

const CONSUMERS: [&str; 12] = [
    "@KafkaListener",
    "@RabbitListener",
    "@SqsListener",
    "@JmsListener",
    "@EventPattern(",
    "@MessagePattern(",
    "ReceiveEndpoint(",
    "KafkaConsumer(",
    ".subscribe(",
    ".Subscribe(",
    "consumer.subscribe",
    "QueueName =",
];
const PUBLISHERS: [&str; 11] = [
    "kafkaTemplate.send(",
    "KafkaTemplate",
    ".convertAndSend(",
    "sqsTemplate.send(",
    "ProduceAsync(",
    "producer.send(",
    ".produce(",
    "FutureRecord::to(",
    ".emit(",
    ".Publish(\"",
    ".publish(\"",
];
const SENDERS: [&str; 7] = [
    "KafkaTemplate",
    "RabbitTemplate",
    "JmsTemplate",
    "SqsTemplate",
    "KafkaProducer",
    "IProducer<",
    "StreamBridge",
];
const SENDS: [&str; 4] = ["send(", "convertAndSend(", "ProduceAsync(", "Produce("];
const GENERIC_CONSUMERS: [&str; 2] = ["IConsumer<", "IHandleMessages<"];
const GENERIC_PUBLISHERS: [&str; 4] = [".Publish<", ".Send<", ".Publish(new ", ".Send(new "];
const NEAR: usize = 3;

fn generic(code: &str, marker: &str) -> Option<String> {
    let rest = &code[code.find(marker)? + marker.len()..];
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then(|| format!("type {name}"))
}

const NAMED: [&str; 4] = ["topics", "queues", "destination", "topic"];
const OTHERS: [&str; 6] = [
    "groupId",
    "containerFactory",
    "concurrency",
    "id =",
    "id=",
    "errorHandler",
];

fn keyed(text: &str, key: &str) -> Option<usize> {
    text.match_indices(key).map(|(at, _)| at).find(|at| {
        let before = text[..*at].chars().next_back();
        let after = text[at + key.len()..].trim_start().chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '.' || c == '{')
            && matches!(after, Some('=' | ':'))
    })
}

fn channels(code: &str, marker: &str) -> Vec<String> {
    let at = code.find(marker).map_or(0, |at| at + marker.len());
    let rest = &code[at..];
    let rest = NAMED
        .iter()
        .find_map(|key| keyed(rest, key).map(|from| &rest[from..]))
        .unwrap_or(rest);
    let end = OTHERS
        .iter()
        .filter_map(|key| rest.find(key))
        .min()
        .unwrap_or(rest.len());
    literals(&rest[..end])
        .iter()
        .filter_map(|raw| channel(raw))
        .collect()
}

fn identifier(text: &str) -> Option<String> {
    let name: String = text
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    name.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        .then_some(name)
}

fn sender(code: &str, kind: &str) -> Option<String> {
    let at = code.find(kind)?;
    let before = code[..at].trim_end();
    if let Some(typed) = before.strip_suffix(':') {
        return identifier(typed.trim_end().rsplit(char::is_whitespace).next()?);
    }
    let mut rest = code[at + kind.trim_end_matches('<').len()..].trim_start();
    if rest.starts_with('<') {
        let mut depth = 0usize;
        let end = rest.char_indices().find_map(|(index, c)| {
            depth = match c {
                '<' => depth + 1,
                '>' => depth.saturating_sub(1),
                _ => depth,
            };
            (depth == 0).then_some(index + 1)
        })?;
        rest = rest[end..].trim_start();
    }
    identifier(rest)
}

fn senders(lines: &[&str]) -> Vec<String> {
    let mut markers = Vec::new();
    for code in lines.iter().map(|line| line.trim()) {
        for name in SENDERS.iter().filter_map(|kind| sender(code, kind)) {
            markers.extend(SENDS.iter().map(|send| format!("{name}.{send}")));
        }
    }
    markers
}

fn go_topic(lines: &[&str], index: usize) -> Option<Kind> {
    let code = lines[index].trim();
    if !code.starts_with("Topic:") {
        return None;
    }
    let from = index.saturating_sub(NEAR);
    let near = lines[from..=index].join(" ");
    Some(match near.contains("Reader") {
        true => Kind::Consumes,
        false => Kind::Publishes,
    })
}

fn each(kind: Kind, names: Vec<String>, line: usize, found: &mut Vec<Found>) {
    for name in names {
        found.push(Found::new(kind, "", name, line));
    }
}

pub fn scan(text: &str) -> Vec<Found> {
    let lines: Vec<&str> = text.lines().collect();
    let sent = senders(&lines);
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let code = line.trim();
        let line_no = index + 1;
        for marker in GENERIC_CONSUMERS {
            each(
                Kind::Consumes,
                generic(code, marker).into_iter().collect(),
                line_no,
                &mut found,
            );
        }
        for marker in GENERIC_PUBLISHERS {
            each(
                Kind::Publishes,
                generic(code, marker).into_iter().collect(),
                line_no,
                &mut found,
            );
        }
        if let Some(kind) = go_topic(&lines, index) {
            each(kind, channels(code, "Topic:"), line_no, &mut found);
            continue;
        }
        if let Some(marker) = CONSUMERS.iter().find(|marker| code.contains(*marker)) {
            each(Kind::Consumes, channels(code, marker), line_no, &mut found);
        } else if let Some(marker) = PUBLISHERS
            .iter()
            .copied()
            .chain(sent.iter().map(String::as_str))
            .find(|marker| code.contains(*marker) && !channels(code, marker).is_empty())
        {
            let names = channels(code, marker).into_iter().take(1).collect();
            each(Kind::Publishes, names, line_no, &mut found);
        }
    }
    found
}

pub fn contract(declaration: &str, name: &str) -> bool {
    const KINDS: [&str; 6] = [
        "class ",
        "record ",
        "interface ",
        "struct ",
        "type ",
        "enum ",
    ];
    const SUFFIXES: [&str; 9] = [
        "Event",
        "Message",
        "Command",
        "Request",
        "Response",
        "Dto",
        "DTO",
        "Contract",
        "Notification",
    ];
    KINDS.iter().any(|kind| declaration.contains(kind))
        && SUFFIXES
            .iter()
            .any(|suffix| name.ends_with(suffix) && name.len() > suffix.len())
}

pub fn behaviour(text: &str, name: &str) -> bool {
    let unit = format!("struct {name};");
    let implemented = format!(" for {name} {{");
    text.lines().any(|line| {
        let line = line.trim();
        line.contains(&unit) || (line.starts_with("impl") && line.contains(&implemented))
    })
}

#[cfg(test)]
mod tests;
