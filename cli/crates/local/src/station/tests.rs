use super::{arguments, image};

#[test]
fn the_station_shares_the_sandbox_network_and_holds_no_project_file() {
    let line = arguments("box-station", "box", "/opt/program", (7, 8));
    let has = |wanted: &str| line.iter().any(|each| each == wanted);
    assert!(has("container:box") && has("7:8") && has("--rm") && has("no-new-privileges"));
    let mounts: Vec<&String> = line
        .iter()
        .filter(|each| each.starts_with("type="))
        .collect();
    assert_eq!(mounts.len(), 1);
    assert!(mounts[0].contains("source=/opt/program,") && mounts[0].ends_with("readonly"));
    assert_eq!(line.last().map(String::as_str), Some("station"));
    assert!(has(&image()));
}
