use super::*;

#[test]
fn the_parts_of_a_split_model_are_named_in_order() {
    let names = split_names(Path::new("/m/Big-00001-of-00003.gguf"));
    let wanted = [
        "/m/Big-00001-of-00003.gguf",
        "/m/Big-00002-of-00003.gguf",
        "/m/Big-00003-of-00003.gguf",
    ];
    let names: Vec<String> = names
        .iter()
        .map(|name| name.display().to_string())
        .collect();
    assert_eq!(names, wanted);
}

#[test]
fn a_model_in_one_file_is_its_own_only_part() {
    assert_eq!(
        split_names(Path::new("/m/one.gguf")),
        vec![PathBuf::from("/m/one.gguf")]
    );
}

#[test]
fn a_row_of_quantized_weights_takes_whole_blocks() {
    assert_eq!(Kind::Q8.row_bytes(2048), 64 * 34);
    assert_eq!(Kind::Q4K.row_bytes(2048), 8 * 144);
}
