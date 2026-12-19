use sdk::Turn;
pub use sdk::hook::Stream;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Both(String),
    Shown(String),
}

pub trait Shape: Sync {
    fn request(&self, turn: &mut Turn) -> Result<(), String>;

    fn piece(&self, kind: Stream, text: &str, last: bool) -> Option<Piece>;
}

pub(crate) fn sent<'t>(
    shape: Option<&dyn Shape>,
    turn: &'t Turn,
    copy: &'t mut Option<Turn>,
) -> Result<&'t Turn, String> {
    let Some(shape) = shape else {
        return Ok(turn);
    };
    let mut shaped = turn.clone();
    shape.request(&mut shaped)?;
    Ok(copy.insert(shaped))
}
