use super::*;
use crate::value::texts;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("browser-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn only_files_inside_the_workspace_are_read() {
    let root = temp("root");
    let other = temp("other");
    fs::write(root.join("a.png"), b"png").unwrap();
    fs::write(other.join("b.txt"), b"txt").unwrap();
    let path = |dir: &Path, name: &str| string(dir.join(name).display().to_string());
    let input = object(vec![
        ("paths", Value::Array(vec![path(&root, "a.png")])),
        ("ref", string("ref_1")),
    ]);
    let prepared = attach(&input, &root, 1024).unwrap();
    let file = &list(&prepared, "files")[0];
    assert_eq!(
        (text(file, "name"), text(file, "mimeType")),
        ("a.png", "image/png")
    );
    assert_eq!(text(file, "data"), base64::encode(b"png"));
    let outside = object(vec![("paths", Value::Array(vec![path(&other, "b.txt")]))]);
    assert!(
        attach(&outside, &root, 1024)
            .unwrap_err()
            .contains("outside the workspace")
    );
    let relative = object(vec![("paths", Value::Array(vec![string("a.png")]))]);
    assert!(attach(&relative, &root, 1024).is_err());
    assert!(attach(&input, &root, 2).unwrap_err().contains("MB"));
    let _ = (fs::remove_dir_all(root), fs::remove_dir_all(other));
}

#[test]
fn images_asked_to_be_saved_land_in_the_folder_and_are_named_in_the_answer() {
    let root = temp("save");
    let answer = json::parse(&format!(
            r#"{{"content":[{{"type":"text","text":"Captured"}},{{"type":"image","data":"{}","mimeType":"image/jpeg"}}]}}"#,
            base64::encode(b"jpeg")
        ))
        .unwrap();
    let saved = texts(&save_images(answer, &root));
    let path = saved
        .lines()
        .last()
        .unwrap()
        .trim_start_matches("Saved to: ");
    assert_eq!(fs::read(path).unwrap(), b"jpeg");
    assert!(path.contains(&toolbox::brand::fill("{folder}/browser/screenshot-")));
    let again = keep(&root, "x.gif", b"1").unwrap();
    assert_ne!(keep(&root, "x.gif", b"2").unwrap(), again);
    let _ = fs::remove_dir_all(root);
}
