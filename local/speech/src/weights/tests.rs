use super::Weights;
use std::path::PathBuf;

fn file(name: &str, header: &str, values: &[f32]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("weights-{name}-{}", std::process::id()));
    let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
    bytes.extend(header.as_bytes());
    bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn refused(name: &str, header: &str) {
    let path = file(name, header, &[1.0, 2.0]);
    let error = Weights::open(&path).err().unwrap_or_default();
    std::fs::remove_file(path).unwrap();
    assert!(
        error.contains("download the voice again"),
        "{name}: {error}"
    );
}

#[test]
fn an_array_is_read_with_its_shape() {
    let header =
        r#"{"__metadata__":{"a":"b"},"x":{"dtype":"F32","shape":[2,1],"data_offsets":[4,12]}}"#;
    let path = file("whole", header, &[9.0, 1.5, -2.0]);
    let weights = Weights::open(&path).unwrap();
    assert!(weights.has("x") && !weights.has("__metadata__"));
    assert_eq!(weights.shaped("x", &[2, 1]), Ok(vec![1.5, -2.0]));
    assert!(weights.shaped("x", &[1, 2]).is_err());
    assert!(weights.array("y").is_err());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_file_that_lies_about_its_sizes_is_refused() {
    refused(
        "past",
        r#"{"x":{"dtype":"F32","shape":[4],"data_offsets":[0,16]}}"#,
    );
    refused(
        "uneven",
        r#"{"x":{"dtype":"F32","shape":[1],"data_offsets":[0,8]}}"#,
    );
    refused(
        "half",
        r#"{"x":{"dtype":"F16","shape":[2],"data_offsets":[0,4]}}"#,
    );
    refused(
        "backwards",
        r#"{"x":{"dtype":"F32","shape":[1],"data_offsets":[8,4]}}"#,
    );
}

#[test]
fn a_header_longer_than_the_file_is_refused() {
    let path = std::env::temp_dir().join(format!("weights-long-{}", std::process::id()));
    std::fs::write(&path, 999u64.to_le_bytes()).unwrap();
    assert!(Weights::open(&path).is_err());
    std::fs::remove_file(path).unwrap();
}
