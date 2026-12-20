const ONLY: &str = "sound is played only on a Mac";

pub struct Speaker(());

impl Speaker {
    pub fn open(_rate: u32) -> Result<Self, String> {
        Err(ONLY.to_string())
    }

    pub fn play(&self, _samples: &[f32]) -> Result<(), String> {
        Err(ONLY.to_string())
    }

    pub fn finish(self) -> Result<(), String> {
        Err(ONLY.to_string())
    }
}
