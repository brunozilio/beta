use sdk::Turn;
pub use sdk::hook::Stream;

pub trait Shape: Sync {
    fn request(&self, turn: &mut Turn) -> Result<(), String>;

    fn piece(&self, kind: Stream, text: &str, last: bool) -> Option<String>;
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
