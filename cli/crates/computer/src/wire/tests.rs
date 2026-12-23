use super::{decode, encode};
use sdk::{Image, Output};

#[test]
fn an_outcome_crosses_with_its_images_or_its_problem() {
    let output = Output {
        text: "done".to_string(),
        images: vec![Image {
            media_type: "image/png".to_string(),
            data: "aGk=".to_string(),
        }],
    };
    assert_eq!(decode(&encode(&Ok(output.clone()))), Ok(output));
    let failed = Err("no".to_string());
    assert_eq!(decode(&encode(&failed)), failed);
    let relayed = r#"{"error":{"message":"not offered"}}"#;
    assert_eq!(decode(relayed), Err("not offered".to_string()));
    assert!(decode("<html>").is_err());
}
