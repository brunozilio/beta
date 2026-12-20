use std::f64::consts::PI;

pub const RATE: u32 = 16_000;
pub const BANDS: usize = 128;
const WINDOW: usize = 400;
const HOP: usize = 160;
const SIZE: usize = 512;
const BINS: usize = SIZE / 2 + 1;
const EMPHASIS: f32 = 0.97;
const GUARD: f32 = 1.0 / 16_777_216.0;
const LEAST: f32 = 1e-5;

pub struct Features {
    pub values: Vec<f32>,
    pub frames: usize,
}

fn window() -> Vec<f64> {
    let mut shaped = vec![0.0; SIZE];
    let front = (SIZE - WINDOW) / 2;
    for (at, value) in shaped[front..front + WINDOW].iter_mut().enumerate() {
        *value = 0.5 * (1.0 - (2.0 * PI * at as f64 / (WINDOW - 1) as f64).cos());
    }
    shaped
}

fn to_mel(hertz: f64) -> f64 {
    let step = 200.0 / 3.0;
    let edge = 1000.0 / step;
    match hertz >= 1000.0 {
        true => edge + (hertz / 1000.0).ln() / (6.4f64.ln() / 27.0),
        false => hertz / step,
    }
}

fn to_hertz(mel: f64) -> f64 {
    let step = 200.0 / 3.0;
    let edge = 1000.0 / step;
    match mel >= edge {
        true => 1000.0 * ((6.4f64.ln() / 27.0) * (mel - edge)).exp(),
        false => step * mel,
    }
}

fn filters() -> Vec<f64> {
    let top = to_mel(f64::from(RATE) / 2.0);
    let points: Vec<f64> = (0..BANDS + 2)
        .map(|at| to_hertz(top * at as f64 / (BANDS + 1) as f64))
        .collect();
    let mut bank = vec![0.0; BANDS * BINS];
    for band in 0..BANDS {
        let (low, middle, high) = (points[band], points[band + 1], points[band + 2]);
        let scale = 2.0 / (high - low);
        for bin in 0..BINS {
            let hertz = f64::from(RATE) / 2.0 * bin as f64 / (BINS - 1) as f64;
            let rising = (hertz - low) / (middle - low);
            let falling = (high - hertz) / (high - middle);
            bank[band * BINS + bin] = rising.min(falling).max(0.0) * scale;
        }
    }
    bank
}

fn transform(real: &mut [f64], imaginary: &mut [f64]) {
    let size = real.len();
    let mut swapped = 0;
    for at in 1..size {
        let mut bit = size >> 1;
        while swapped & bit != 0 {
            swapped ^= bit;
            bit >>= 1;
        }
        swapped |= bit;
        if at < swapped {
            real.swap(at, swapped);
            imaginary.swap(at, swapped);
        }
    }
    let mut span = 2;
    while span <= size {
        let angle = -2.0 * PI / span as f64;
        for start in (0..size).step_by(span) {
            for at in 0..span / 2 {
                let (sin, cos) = (angle * at as f64).sin_cos();
                let (one, two) = (start + at, start + at + span / 2);
                let turned_real = real[two] * cos - imaginary[two] * sin;
                let turned_imaginary = real[two] * sin + imaginary[two] * cos;
                real[two] = real[one] - turned_real;
                imaginary[two] = imaginary[one] - turned_imaginary;
                real[one] += turned_real;
                imaginary[one] += turned_imaginary;
            }
        }
        span <<= 1;
    }
}

fn powers(samples: &[f32]) -> (Vec<f64>, usize) {
    let mut padded = vec![0.0f64; samples.len() + SIZE];
    for (at, sample) in samples.iter().enumerate() {
        let before = if at == 0 { 0.0 } else { samples[at - 1] };
        let emphasized = if at == 0 {
            *sample
        } else {
            sample - EMPHASIS * before
        };
        padded[SIZE / 2 + at] = f64::from(emphasized);
    }
    let frames = 1 + samples.len() / HOP;
    let shape = window();
    let mut all = vec![0.0; frames * BINS];
    let mut real = vec![0.0; SIZE];
    let mut imaginary = vec![0.0; SIZE];
    for frame in 0..frames {
        let piece = &padded[frame * HOP..frame * HOP + SIZE];
        for at in 0..SIZE {
            real[at] = piece[at] * shape[at];
            imaginary[at] = 0.0;
        }
        transform(&mut real, &mut imaginary);
        for bin in 0..BINS {
            all[frame * BINS + bin] = real[bin] * real[bin] + imaginary[bin] * imaginary[bin];
        }
    }
    (all, frames)
}

fn normalized(values: &mut [f32], frames: usize) {
    for band in 0..BANDS {
        let column = || (0..frames).map(|frame| values[frame * BANDS + band]);
        let mean = column().sum::<f32>() / frames as f32;
        let spread = column()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f32>();
        let deviation = (spread / (frames.max(2) - 1) as f32).sqrt();
        for frame in 0..frames {
            let value = &mut values[frame * BANDS + band];
            *value = (*value - mean) / (deviation + LEAST);
        }
    }
}

pub fn features(samples: &[f32]) -> Features {
    let (power, frames) = powers(samples);
    let bank = filters();
    let mut values = vec![0.0f32; frames * BANDS];
    for frame in 0..frames {
        let spectrum = &power[frame * BINS..(frame + 1) * BINS];
        for band in 0..BANDS {
            let weights = &bank[band * BINS..(band + 1) * BINS];
            let sum: f64 = weights.iter().zip(spectrum).map(|(w, p)| w * p).sum();
            values[frame * BANDS + band] = (sum as f32 + GUARD).ln();
        }
    }
    normalized(&mut values, frames);
    Features { values, frames }
}

#[cfg(test)]
mod tests;
