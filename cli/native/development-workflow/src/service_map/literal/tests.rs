use super::*;

#[test]
fn literals_are_read_in_any_quote_with_escapes() {
    let line = r#"get("/orders/{id}", 'a\'b', `${API}/x`) // "unclosed"#;
    assert_eq!(literals(line), vec!["/orders/{id}", "a'b", "${API}/x"]);
    assert_eq!(
        after("@GetMapping(value = \"/x\")", "@GetMapping"),
        Some("/x".into())
    );
    assert_eq!(after("@GetMapping", "@GetMapping"), None);
}

#[test]
fn every_way_to_name_a_path_parameter_becomes_a_star() {
    for raw in [
        "/orders/{id}",
        "/orders/:id",
        "/orders/<int:id>",
        "/orders/{id:int}",
        "orders/${id}",
        "/orders/%s/",
    ] {
        assert_eq!(normalize(raw), "/orders/*", "{raw}");
    }
    assert_eq!(
        normalize("http://orders-svc:8080/api/Orders?x=1"),
        "/api/orders"
    );
    assert_eq!(joined("/api/invoices", "{id}"), "/api/invoices/*");
    assert_eq!(joined("/api", "~/health"), "/health");
    assert_eq!(joined("", ""), "/");
}

#[test]
fn a_call_path_needs_a_path_or_a_base_address_before_it() {
    assert_eq!(call_path("/customers/{id}"), Some("/customers/*".into()));
    assert_eq!(
        call_path("${ORDERS_URL}/orders/${id}"),
        Some("/orders/*".into())
    );
    assert_eq!(call_path("{base_url}/invoices"), Some("/invoices".into()));
    assert_eq!(
        call_path("http://billing:80/invoices"),
        Some("/invoices".into())
    );
    assert_eq!(call_path("${id}/orders"), None);
    assert_eq!(call_path("text/plain"), None);
    assert_eq!(call_path("/{id}"), None);
    assert_eq!(call_path("a b/c"), None);
    assert_eq!(
        host("https://Orders-Service:8080/x"),
        Some("orders-service".into())
    );
    assert_eq!(host("http://${HOST}/x"), None);
}

#[test]
fn a_channel_is_a_short_name_never_a_path_or_an_address() {
    assert_eq!(channel(" order-created "), Some("order-created".into()));
    assert_eq!(channel("${orders.topic}"), Some("${orders.topic}".into()));
    assert_eq!(channel("#{'orders'}"), Some("#{'orders'}".into()));
    for raw in [
        "",
        "/x",
        "a b",
        "http://q",
        &"x".repeat(201),
        "{text}\\n",
        ">",
        ",",
    ] {
        assert_eq!(channel(raw), None);
    }
}
