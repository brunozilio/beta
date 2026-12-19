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

#[test]
fn a_rust_type_that_implements_a_trait_or_holds_nothing_is_behaviour_not_a_contract() {
    let reminder = "pub struct PullRequest;\nimpl Reminder for PullRequest {\n}";
    let tool = "pub struct RunCommand {\n    queue: Queue,\n}\nimpl Tool for RunCommand {\n}";
    let message = "pub struct OrderCreatedEvent {\n    id: String,\n}\nimpl OrderCreatedEvent {\n}";
    assert!(behaviour(reminder, "PullRequest"));
    assert!(behaviour(tool, "RunCommand"));
    assert!(!behaviour(message, "OrderCreatedEvent"));
}
