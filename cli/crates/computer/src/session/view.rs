use super::{Desk, said};
use crate::port::{Display, Frame, Picture};
use encoding::base64;
use json::Value;
use sdk::{Image, Output};

const LONGEST_EDGE: f64 = 1568.0;
const MOST_PIXELS: f64 = 1_150_000.0;
const EMPTY: u8 = 32;

pub(super) fn scale(width: u32, height: u32) -> f64 {
    let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let edge = LONGEST_EDGE / width.max(height);
    let area = (MOST_PIXELS / (width * height)).sqrt();
    edge.min(area).min(1.0)
}

fn paste(canvas: &mut Picture, picture: &Picture, (left, top): (i64, i64)) {
    let (width, height) = (i64::from(canvas.width), i64::from(canvas.height));
    let from = (-left).clamp(0, i64::from(picture.width));
    let until = (width - left).clamp(from, i64::from(picture.width));
    let span = ((until - from) * 3) as usize;
    for row in 0..i64::from(picture.height) {
        let y = top + row;
        if y < 0 || y >= height || span == 0 {
            continue;
        }
        let source = ((row * i64::from(picture.width) + from) * 3) as usize;
        let target = ((y * width + left + from) * 3) as usize;
        if let (Some(into), Some(taken)) = (
            canvas.rgb.get_mut(target..target + span),
            picture.rgb.get(source..source + span),
        ) {
            into.copy_from_slice(taken);
        }
    }
}

pub(crate) fn shrunk(picture: &Picture, (width, height): (u32, u32)) -> Picture {
    let edge =
        |at: u32, of: u32, from: u32| (u64::from(at) * u64::from(from) / u64::from(of)) as usize;
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        let top = edge(y, height, picture.height);
        let bottom = edge(y + 1, height, picture.height).max(top + 1);
        for x in 0..width {
            let left = edge(x, width, picture.width);
            let right = edge(x + 1, width, picture.width).max(left + 1);
            rgb.extend(average(picture, (left, right), (top, bottom)));
        }
    }
    Picture { width, height, rgb }
}

fn average(
    picture: &Picture,
    (left, right): (usize, usize),
    (top, bottom): (usize, usize),
) -> [u8; 3] {
    let mut sum = [0u32; 3];
    for row in top..bottom {
        let start = (row * picture.width as usize + left) * 3;
        let end = start + (right - left) * 3;
        let (pixels, _) = picture.rgb[start..end].as_chunks::<3>();
        for [red, green, blue] in pixels {
            sum[0] += u32::from(*red);
            sum[1] += u32::from(*green);
            sum[2] += u32::from(*blue);
        }
    }
    let count = ((bottom - top) * (right - left)) as u32;
    sum.map(|total| (total / count) as u8)
}

fn fitted(picture: Picture) -> Picture {
    let by = scale(picture.width, picture.height);
    if by >= 1.0 {
        return picture;
    }
    let size = |of: u32| ((f64::from(of) * by) as u32).max(1);
    shrunk(&picture, (size(picture.width), size(picture.height)))
}

fn shown(picture: &Picture, text: String) -> Result<Output, String> {
    Ok(Output {
        text,
        images: vec![Image {
            media_type: "image/png".to_string(),
            data: base64::encode(&crate::png::png(picture)),
        }],
    })
}

fn drawn(display: &Display, taken: Vec<(Frame, Picture)>, (factor, sharp): (u32, bool)) -> Picture {
    let (width, height) = (display.frame.width * factor, display.frame.height * factor);
    let mut canvas = Picture {
        width,
        height,
        rgb: vec![EMPTY; width as usize * height as usize * 3],
    };
    for (frame, picture) in taken {
        let size = (frame.width * factor, frame.height * factor);
        let picture = match sharp && (picture.width, picture.height) != size {
            true => shrunk(&picture, size),
            false => picture,
        };
        let left = i64::from(frame.x) - i64::from(display.frame.x);
        let top = i64::from(frame.y) - i64::from(display.frame.y);
        let factor = i64::from(factor);
        paste(&mut canvas, &picture, (left * factor, top * factor));
    }
    canvas
}

impl Desk {
    fn composed(&mut self, sharp: bool) -> Result<(Display, Picture, u32), String> {
        let display = self.screen()?;
        let (mut taken, mut refused) = (Vec::new(), None);
        for window in self.visible()?.into_iter().rev() {
            let picture = match sharp {
                true => self.desktop.native(&window),
                false => self.desktop.capture(&window),
            };
            match picture {
                Ok(picture) => taken.push((window.frame, picture)),
                Err(problem) => refused = Some(problem),
            }
        }
        if let Some(problem) = refused.filter(|_| taken.is_empty()) {
            return Err(problem);
        }
        let ratios = taken
            .iter()
            .map(|(frame, picture)| picture.width / frame.width.max(1));
        let factor = ratios.max().filter(|_| sharp).unwrap_or(1).max(1);
        Ok((
            display.clone(),
            drawn(&display, taken, (factor, sharp)),
            factor,
        ))
    }

    pub(super) fn screenshot(&mut self) -> Result<Output, String> {
        let (display, canvas, _) = self.composed(false)?;
        let others: Vec<String> = self
            .desktop
            .displays()?
            .into_iter()
            .map(|d| d.name)
            .collect();
        let note = match others.len() {
            0 | 1 => String::new(),
            _ => format!("display {} of {}", display.name, others.join(", ")),
        };
        shown(&fitted(canvas), note)
    }

    pub(super) fn zoom(&mut self, input: &Value) -> Result<Output, String> {
        let region = input.get("region").and_then(Value::as_array);
        let region: Vec<f64> = region
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        let [x0, y0, x1, y1] = region[..] else {
            return Err("region must be [x0, y0, x1, y1]".to_string());
        };
        let (display, canvas, factor) = self.composed(true)?;
        let by = scale(display.frame.width, display.frame.height) / f64::from(factor);
        let at = |value: f64, most: u32| ((value / by).max(0.0) as u32).min(most);
        let (left, right) = (at(x0, canvas.width), at(x1, canvas.width));
        let (top, bottom) = (at(y0, canvas.height), at(y1, canvas.height));
        if right <= left || bottom <= top {
            return Err("region is empty or outside the screen".to_string());
        }
        let (width, height) = (right - left, bottom - top);
        let mut cut = Picture {
            width,
            height,
            rgb: vec![EMPTY; width as usize * height as usize * 3],
        };
        paste(&mut cut, &canvas, (-i64::from(left), -i64::from(top)));
        shown(&fitted(cut), String::new())
    }

    pub(super) fn switch(&mut self, input: &Value) -> Result<Output, String> {
        let name = input.get("display").and_then(Value::as_str);
        let name = name.ok_or("display is missing")?;
        let displays = self.desktop.displays()?;
        if name != "auto" && !displays.iter().any(|each| each.name == name) {
            let known: Vec<&str> = displays.iter().map(|each| each.name.as_str()).collect();
            return Err(format!("no such display; there are {}", known.join(", ")));
        }
        self.display = (name != "auto").then(|| name.to_string());
        said("switched")
    }
}
