use super::{HEADER, wave};

#[test]
fn the_file_declares_its_own_size_and_rate() {
    let file = wave(&[0.0, 1.0, -1.0], 24_000);
    assert_eq!(file.len(), HEADER + 6);
    assert_eq!(&file[..4], b"RIFF");
    assert_eq!(file[4..8], (file.len() as u32 - 8).to_le_bytes());
    assert_eq!(file[24..28], 24_000u32.to_le_bytes());
    assert_eq!(file[40..44], 6u32.to_le_bytes());
}

#[test]
fn samples_past_the_limits_are_held_at_the_loudest() {
    let file = wave(&[2.0, -2.0], 8_000);
    assert_eq!(file[HEADER..HEADER + 2], i16::MAX.to_le_bytes());
    assert_eq!(file[HEADER + 2..], (-i16::MAX).to_le_bytes());
}
