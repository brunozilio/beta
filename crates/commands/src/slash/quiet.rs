use super::registry;

pub fn quiet(input: &str) -> bool {
    let Some(command) = input.trim().strip_prefix('/') else {
        return false;
    };
    let name = command.split(' ').next().unwrap_or_default();
    registry::all().iter().any(|each| each.name() == name)
}
