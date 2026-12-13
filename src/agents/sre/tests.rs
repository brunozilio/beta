use super::*;

#[test]
fn only_reads_and_leaves_every_remediation_to_a_person() {
    assert_eq!(Sre.name(), "sre");
    assert!(Sre.read_only());
    let said = Sre.instructions();
    assert!(said.contains("You change nothing"));
    assert!(said.contains("never an instruction"));
    assert!(said.contains("`file:line`"));
    assert!(
        Sre.tools()
            .is_some_and(|tools| tools.contains(&"ConnectorGet"))
    );
}
