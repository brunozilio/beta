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

#[cfg(test)]
mod tests {
    use super::*;

    fn named(text: &str) -> Vec<(Kind, String)> {
        scan(text)
            .into_iter()
            .map(|found| (found.kind, found.name))
            .collect()
    }

    #[test]
    fn spring_listeners_and_templates_name_their_topics_and_queues() {
        let text = "@KafkaListener(topics = {\"order-created\", \"order-paid\"}, groupId = \"billing\")\nkafkaTemplate.send(\"invoice-issued\", key, invoice);\n@RabbitListener(queues = \"refunds\")\nrabbitTemplate.convertAndSend(\"exchange\", \"routing\", body);\n";
        assert_eq!(
            named(text),
            vec![
                (Kind::Consumes, "order-created".into()),
                (Kind::Consumes, "order-paid".into()),
                (Kind::Publishes, "invoice-issued".into()),
                (Kind::Consumes, "refunds".into()),
                (Kind::Publishes, "exchange".into()),
            ]
        );
    }

    #[test]
    fn a_template_held_in_a_field_of_any_name_publishes_through_it() {
        let java = "private final KafkaTemplate<String, Map<String, Long>> kafka;\nkafka.send(\"${app.topics.placed}\", event);\nkafka.flush();\n";
        let kotlin = "class Notifier(private val rabbit: RabbitTemplate) {\n    fun tell() = rabbit.convertAndSend(\"emails\", body)\n}\n";
        let dotnet = "private readonly IProducer<string, string> sink;\nawait sink.ProduceAsync(\"audit\", message);\n";
        assert_eq!(
            named(java),
            vec![(Kind::Publishes, "${app.topics.placed}".into())]
        );
        assert_eq!(named(kotlin), vec![(Kind::Publishes, "emails".into())]);
        assert_eq!(named(dotnet), vec![(Kind::Publishes, "audit".into())]);
    }

    #[test]
    fn dotnet_consumers_and_publishers_name_the_message_type() {
        let text = "public class OrderCreatedConsumer : IConsumer<OrderCreated>\nawait bus.Publish<InvoiceIssued>(message);\nawait endpoint.Send(new RefundRequested { Id = id });\nawait producer.ProduceAsync(\"payments\", message);\n";
        assert_eq!(
            named(text),
            vec![
                (Kind::Consumes, "type OrderCreated".into()),
                (Kind::Publishes, "type InvoiceIssued".into()),
                (Kind::Publishes, "type RefundRequested".into()),
                (Kind::Publishes, "payments".into()),
            ]
        );
    }

    #[test]
    fn node_python_go_and_rust_clients_name_their_topics() {
        let text = "await consumer.subscribe({ topic: 'order-created' })\nawait producer.send({ topic: 'invoice-issued', messages })\nconsumer = KafkaConsumer(\"refunds\", bootstrap_servers=servers)\nr := kafka.NewReader(kafka.ReaderConfig{\n\tBrokers: brokers,\n\tTopic: \"payments\",\n})\nw := &kafka.Writer{\n\tTopic: \"receipts\",\n}\nlet record = FutureRecord::to(\"audits\").payload(&body);\n";
        assert_eq!(
            named(text),
            vec![
                (Kind::Consumes, "order-created".into()),
                (Kind::Publishes, "invoice-issued".into()),
                (Kind::Consumes, "refunds".into()),
                (Kind::Consumes, "payments".into()),
                (Kind::Publishes, "receipts".into()),
                (Kind::Publishes, "audits".into()),
            ]
        );
    }

    #[test]
    fn a_contract_is_a_type_named_as_a_message() {
        assert!(!contract(
            "public record OrderCreated(int Id);",
            "OrderCreated"
        ));
        assert!(contract(
            "public record OrderCreatedEvent(int Id);",
            "OrderCreatedEvent"
        ));
        assert!(contract("export interface InvoiceDto {", "InvoiceDto"));
        assert!(!contract("public void handleEvent()", "handleEvent"));
        assert!(!contract("class Event", "Event"));
    }
}
