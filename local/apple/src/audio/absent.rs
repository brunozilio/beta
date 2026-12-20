const ONLY: &str = "sound is played and heard only on a Mac";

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

pub struct Duplex(());

impl Duplex {
    pub fn open(_rate: u32) -> Result<Self, String> {
        Err(ONLY.to_string())
    }

    pub fn heard(&self) -> Vec<f32> {
        Vec::new()
    }

    pub fn play(&self, _samples: &[f32]) -> Result<(), String> {
        Err(ONLY.to_string())
    }

    pub fn hush(&self) {}

    pub fn playing(&self) -> bool {
        false
    }
}
