pub use crate::hash::fnv1a;

pub fn key(run: &str, node: &str, visit: u32, attempt: u32) -> String {
    let mut framed = Vec::new();
    for part in [run, node] {
        framed.extend_from_slice(&(part.len() as u64).to_be_bytes());
        framed.extend_from_slice(part.as_bytes());
    }
    framed.extend_from_slice(&visit.to_be_bytes());
    framed.extend_from_slice(&attempt.to_be_bytes());
    format!("{:032x}", fnv1a(&framed))
}

#[cfg(test)]
mod tests;
