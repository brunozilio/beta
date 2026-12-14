use super::*;

#[test]
fn a_call_fits_a_route_whole_by_its_end_or_without_its_last_parameter() {
    assert_eq!(
        fits("/orders/*", "/orders/{id}".replace("{id}", "*").as_str()),
        Some(true)
    );
    assert_eq!(fits("/api/v1/orders/1", "/orders/*"), Some(false));
    assert_eq!(fits("/carts", "/carts/*"), Some(false));
    assert_eq!(fits("/carts", "/*"), None);
    assert_eq!(fits("/a/b", "/c/b"), None);
    assert_eq!(methods("GET", "POST"), None);
    assert_eq!(methods("ANY", "POST"), Some(false));
    assert_eq!(methods("GET", "GET"), Some(true));
    assert_eq!(literal("/api/orders/*"), 2);
}
