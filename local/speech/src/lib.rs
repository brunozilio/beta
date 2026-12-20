mod conv;
mod hearing;
mod kokoro;
mod ops;
mod portuguese;
mod tensor;
mod wave;
mod weights;

pub use hearing::{Ear, Heard, RATE as LISTENING_RATE, Shrink, Turns};
pub use kokoro::{Manner, RATE, Voice};
pub use portuguese::parts;
pub use wave::wave;
