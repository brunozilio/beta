use super::*;

#[test]
fn asks_for_the_intent_first_and_creates_nothing_before_approval() {
    let said = Story.instructions();
    assert!(said.find("Intent first") < said.find("Write the draft"));
    assert!(said.contains("Given, When, Then"));
    assert!(said.contains("Nothing goes to the tracker before this approval"));
    assert!(said.contains("ConnectorAttach"));
}
