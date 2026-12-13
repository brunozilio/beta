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
