use super::Work;

const ONLY: &str = "local models run only on a Mac with Apple silicon";

pub struct Gpu(());
pub struct Library(());
pub struct Buffer(());
pub struct Pass(());

impl Gpu {
    pub fn open() -> Result<Self, String> {
        Err(ONLY.to_string())
    }

    pub fn library(&self, _source: &str) -> Result<Library, String> {
        Err(ONLY.to_string())
    }

    pub fn buffer(&self, _words: usize) -> Result<Buffer, String> {
        Err(ONLY.to_string())
    }

    pub fn pass(&self) -> Result<Pass, String> {
        Err(ONLY.to_string())
    }
}

impl Buffer {
    pub fn words(&self) -> usize {
        0
    }

    pub fn write(&mut self, _values: &[f32]) -> Result<(), String> {
        Err(ONLY.to_string())
    }

    pub fn write_words(&mut self, _values: &[u32]) -> Result<(), String> {
        Err(ONLY.to_string())
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        &mut []
    }

    pub fn read(&self, _count: usize) -> Result<Vec<f32>, String> {
        Err(ONLY.to_string())
    }
}

impl Pass {
    pub fn run(
        &self,
        _library: &Library,
        _work: Work,
        _buffers: &[&Buffer],
        _values: &[u32],
    ) -> Result<(), String> {
        Err(ONLY.to_string())
    }

    pub fn run_from(
        &self,
        _library: &Library,
        _work: Work,
        _buffers: &[&Buffer],
        _values: &[u32],
        _grid: (&Buffer, usize),
    ) -> Result<(), String> {
        Err(ONLY.to_string())
    }

    pub fn send(&mut self) {}

    pub fn finish(self) -> Result<(), String> {
        Err(ONLY.to_string())
    }
}
