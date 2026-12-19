use super::{decoded, field};

#[test]
fn a_query_is_read_by_name_and_decoded() {
    let query = "code=a%20b%2Bc&state=x+y&code=second";
    assert_eq!(field(query, "code").as_deref(), Some("a b+c"));
    assert_eq!(field(query, "state").as_deref(), Some("x y"));
    assert_eq!(field(query, "cod"), None);
    assert_eq!(decoded("%zz%4"), "??");
}
