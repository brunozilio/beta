use crate::{jpeg, png};

pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub alpha: bool,
}

impl Image {
    pub fn rgb(&self) -> Vec<u8> {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    }
}

pub fn resize(rgb: &[u8], from: (usize, usize), to: (usize, usize)) -> Vec<u8> {
    let wide = widen(rgb, from, to.0);
    let tall = heighten(&wide, (to.0, from.1), to.1);
    tall.iter()
        .map(|v| v.round().clamp(0.0, 255.0) as u8)
        .collect()
}

fn widen(rgb: &[u8], from: (usize, usize), width: usize) -> Vec<f32> {
    let taps = taps(from.0, width);
    let mut out = vec![0f32; width * from.1 * 3];
    for y in 0..from.1 {
        let row = &rgb[y * from.0 * 3..(y + 1) * from.0 * 3];
        for (x, (first, weights)) in taps.iter().enumerate() {
            for c in 0..3 {
                let s: f32 = weights
                    .iter()
                    .enumerate()
                    .map(|(k, w)| w * row[(first + k) * 3 + c] as f32)
                    .sum();
                out[(y * width + x) * 3 + c] = s;
            }
        }
    }
    out
}

fn heighten(values: &[f32], from: (usize, usize), height: usize) -> Vec<f32> {
    let taps = taps(from.1, height);
    let mut out = vec![0f32; from.0 * height * 3];
    for (y, (first, weights)) in taps.iter().enumerate() {
        let target = &mut out[y * from.0 * 3..(y + 1) * from.0 * 3];
        for (k, w) in weights.iter().enumerate() {
            let source = &values[(first + k) * from.0 * 3..(first + k + 1) * from.0 * 3];
            for (t, s) in target.iter_mut().zip(source) {
                *t += w * s;
            }
        }
    }
    out
}

fn cubic(x: f64) -> f64 {
    let a = -0.5;
    let x = x.abs();
    match x {
        x if x < 1.0 => ((a + 2.0) * x - (a + 3.0)) * x * x + 1.0,
        x if x < 2.0 => (((x - 5.0) * x + 8.0) * x - 4.0) * a,
        _ => 0.0,
    }
}

fn taps(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = from as f64 / to as f64;
    let filter = scale.max(1.0);
    let support = 2.0 * filter;
    (0..to)
        .map(|i| {
            let center = (i as f64 + 0.5) * scale;
            let first = ((center - support + 0.5).floor().max(0.0)) as usize;
            let last = ((center + support + 0.5).floor() as usize).min(from);
            let raw: Vec<f64> = (first..last)
                .map(|j| cubic((j as f64 - center + 0.5) / filter))
                .collect();
            let total: f64 = raw.iter().sum();
            (first, raw.iter().map(|w| (w / total) as f32).collect())
        })
        .collect()
}

pub fn decode(data: &[u8]) -> Result<Image, String> {
    if png::is_png(data) {
        return png::decode(data);
    }
    if jpeg::is_jpeg(data) {
        return jpeg::decode(data);
    }
    Err("only PNG and JPEG images can be read".into())
}

#[cfg(test)]
mod tests {
    use super::{Image, decode, resize};

    #[test]
    fn resizing_keeps_a_flat_color_and_scales_both_ways() {
        let flat = [10u8, 200, 30].repeat(7 * 5);
        let smaller = resize(&flat, (7, 5), (3, 2));
        assert_eq!(smaller, [10u8, 200, 30].repeat(6));
        let larger = resize(&flat, (7, 5), (16, 9));
        assert_eq!(larger, [10u8, 200, 30].repeat(16 * 9));
    }
    use crate::base64;

    const RGBA_PNG: &str = concat!(
        "iVBORw0KGgoAAAANSUhEUgAAABUAAAANCAYAAABGkiVgAAAAAXNSR0IArs4c6QAAAERlWElmTU0AKgAAAAgAAYdpAA",
        "QAAAABAAAAGgAAAAAAA6ABAAMAAAABAAEAAKACAAQAAAABAAAAFaADAAQAAAABAAAADQAAAABYi85NAAAAd0lEQVQ4",
        "EWNkYGD4z8PAzkAINzP4NAow8AGV48MsQHkGBhYGYXYgRQQWxmcYSA5iIGmGquEzFGEglQxFNZA0Q1WxuRTTQNIMxf",
        "A+dgMpMBS3gaQZKgPzPn4DSTMUnD4JG0iiocQZSKKhIOXEAeJzFHHmgVXRxFAAqZcK5J7Gop4AAAAASUVORK5CYII=",
    );

    const INTERLACED_PNG: &str = concat!(
        "iVBORw0KGgoAAAANSUhEUgAAABUAAAANCAIAAAG+94KhAAAAAXNSR0IArs4c6QAAAERlWElmTU0AKgAAAAgAAYdpAA",
        "QAAAABAAAAGgAAAAAAA6ABAAMAAAABAAEAAKACAAQAAAABAAAAFaADAAQAAAABAAAADQAAAABYi85NAAAAcUlEQVQo",
        "FeWPPQ6AIAxGXxMSFsPi4sDM7MghOITH8rjWMIAaMGFxMHkL7fdDBdiIimGPcCIr/jEjeR3XZIOHgiy4qySVpQqNpt",
        "T6+1sITiM6ZIeDJu8KmbDditAM116jf+zWf7cWZqu3DZNPszDI3/0HfNEbIelyj1gAAAAASUVORK5CYII=",
    );

    const BASE_JPEG: &str = concat!(
        "/9j/4AAQSkZJRgABAQAASABIAAD/4QBMRXhpZgAATU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAAA6ABAAMAAAABAA",
        "EAAKACAAQAAAABAAAAFaADAAQAAAABAAAADQAAAAD/7QA4UGhvdG9zaG9wIDMuMAA4QklNBAQAAAAAAAA4QklNBCUA",
        "AAAAABDUHYzZjwCyBOmACZjs+EJ+/8AAEQgADQAVAwERAAIRAQMRAf/EAB8AAAEFAQEBAQEBAAAAAAAAAAABAgMEBQ",
        "YHCAkKC//EALUQAAIBAwMCBAMFBQQEAAABfQECAwAEEQUSITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYX",
        "GBkaJSYnKCkqNDU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6",
        "Slpqeoqaqys7S1tre4ubrCw8TFxsfIycrS09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+v/EAB8BAAMBAQEBAQEB",
        "AQEAAAAAAAABAgMEBQYHCAkKC//EALURAAIBAgQEAwQHBQQEAAECdwABAgMRBAUhMQYSQVEHYXETIjKBCBRCkaGxwQ",
        "kjM1LwFWJy0QoWJDThJfEXGBkaJicoKSo1Njc4OTpDREVGR0hJSlNUVVZXWFlaY2RlZmdoaWpzdHV2d3h5eoKDhIWG",
        "h4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uLj5OXm5+jp6vLz9PX29/j5+v",
        "/bAEMAAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB",
        "Af/bAEMBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ",
        "EBAf/dAAQAA//aAAwDAQACEQMRAD8A/nJ+F/7Ev/Hv/wASjptz+49x/sjt/u/UYy3zWScZ/Bar26r/AOS9Pve+vN+U",
        "eDn0m7LC/wDCj/J/y99PP9V6/wA36MfC/wDYl/49v+JRx8v/ACw/2v8AdH8vxFfr+ScZ/B+97dX/APJP+n5JS/1c8H",
        "PpN2WF/wCFDfkX8T/gv9PLsff/AIP/AGJgNLGdIJ+5/wAsPQN/uf1/DOK/Vsv4zfsf43br6/311v8Ahvuf6ecB/Sct",
        "k8f+FB/8u/8Al4/5Zdm/673bl//Q9/8Ahf8As+eCv9G/d9dv/LtH6A/89v8A4n9MV/HGSZ/jPc17faf683e/X8Pe/w",
        "Cbrwd8XeJv9k9/+T/l/Puv7v6/e/eP0Y+GH7Pngr/R/wB31I/5do/QH/nv7e39G/X8kz7G+5r26v8A4Hf/AMl66M/1",
        "b8HPF3ib/ZPf6U/+X8+3+Dy8/RLSX394Q/Z88Ff2YP3fQr/y7R+h/wCmw/r9RnFfq2X59jPYLXt9qXb/AIKXyP8ATv",
        "gXxd4m/sePvbezX8ef8r/uP+uruz//2Q==",
    );

    const PROGRESSIVE_JPEG: &str = concat!(
        "/9j/4AAQSkZJRgABAQAASABIAAD/4QBMRXhpZgAATU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAAA6ABAAMAAAABAA",
        "EAAKACAAQAAAABAAAAFaADAAQAAAABAAAADQAAAAD/7QA4UGhvdG9zaG9wIDMuMAA4QklNBAQAAAAAAAA4QklNBCUA",
        "AAAAABDUHYzZjwCyBOmACZjs+EJ+/8IAEQgADQAVAwEiAAIRAQMRAf/EAB8AAAEFAQEBAQEBAAAAAAAAAAMCBAEFAA",
        "YHCAkKC//EAMMQAAEDAwIEAwQGBAcGBAgGcwECAAMRBBIhBTETIhAGQVEyFGFxIweBIJFCFaFSM7EkYjAWwXLRQ5I0",
        "ggjhU0AlYxc18JNzolBEsoPxJlQ2ZJR0wmDShKMYcOInRTdls1V1pJXDhfLTRnaA40dWZrQJChkaKCkqODk6SElKV1",
        "hZWmdoaWp3eHl6hoeIiYqQlpeYmZqgpaanqKmqsLW2t7i5usDExcbHyMnK0NTV1tfY2drg5OXm5+jp6vP09fb3+Pn6",
        "/8QAHwEAAwEBAQEBAQEBAQAAAAAAAQIAAwQFBgcICQoL/8QAwxEAAgIBAwMDAgMFAgUCBASHAQACEQMQEiEEIDFBEw",
        "UwIjJRFEAGMyNhQhVxUjSBUCSRoUOxFgdiNVPw0SVgwUThcvEXgmM2cCZFVJInotIICQoYGRooKSo3ODk6RkdISUpV",
        "VldYWVpkZWZnaGlqc3R1dnd4eXqAg4SFhoeIiYqQk5SVlpeYmZqgo6SlpqeoqaqwsrO0tba3uLm6wMLDxMXGx8jJyt",
        "DT1NXW19jZ2uDi4+Tl5ufo6ery8/T19vf4+fr/2wBDAAEBAQEBAQIBAQIDAgICAwQDAwMDBAUEBAQEBAUGBQUFBQUF",
        "BgYGBgYGBgYHBwcHBwcICAgICAkJCQkJCQkJCQn/2wBDAQEBAQICAgQCAgQJBgUGCQkJCQkJCQkJCQkJCQkJCQkJCQ",
        "kJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQn/2gAMAwEAAhEDEQAAAfzk+jPs76M+c/L/AIktv1Etv0f/AEC/",
        "/9oACAEBAAEFAtr8Eva/BLs/BP0W1+H7J7Z4fsnaeH7Ll//aAAgBAxEBPwH/AHBz/jYnP9vJfjf+Ni8/sR5L/9oACA",
        "ECEQE/AfhP3tk4v3tltf/aAAgBAQAGPwIdLHS/YYY7f//EADMQAQADAAICAgICAwEBAAACCwERACExQVFhcYGRobHB",
        "8NEQ4fEgMEBQYHCAkKCwwNDg/9oACAEBAAE/If8A4t/+Lf8A4F6T9XrP1et/V//aAAwDAQACEQMRAAAQN5//xAAzEQ",
        "EBAQADAAECBQUBAQABAQkBABEhMRBBUWEgcfCRgaGx0cHh8TBAUGBwgJCgsMDQ4P/aAAgBAxEBPxD+PPrBP4Pvf//a",
        "AAgBAhEBPxDh8tjct//aAAgBAQABPxD9DX6GhBPhX/jH+7/5x/ux/wAOn+7/AP/Z",
    );

    fn read(text: &str) -> Image {
        decode(&base64::decode(text).unwrap()).unwrap()
    }

    fn error(image: &Image, x: usize, y: usize) -> u32 {
        let alpha = image.rgba[(y * image.width + x) * 4 + 3] as usize;
        let want = [x * 12, y * 19, (x + y) * 7]
            .map(|v| (v * 255 + alpha / 2) / alpha)
            .map(|v| v.min(255));
        let at = (y * image.width + x) * 4;
        (0..3)
            .map(|c| (image.rgba[at + c] as i32 - want[c] as i32).unsigned_abs())
            .max()
            .unwrap_or(0)
    }

    fn worst(image: &Image, columns: std::ops::Range<usize>) -> u32 {
        (0..image.height)
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .map(|(x, y)| error(image, x, y))
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn decodes_png_with_alpha_and_interlacing() {
        let rgba = read(RGBA_PNG);
        assert_eq!((rgba.width, rgba.height, rgba.alpha), (21, 13, true));
        assert_eq!(worst(&rgba, 0..10), 0);
        assert!(worst(&rgba, 10..21) <= 2);
        assert_eq!(rgba.rgba[(5 * 21 + 15) * 4 + 3], 128);
        let interlaced = read(INTERLACED_PNG);
        assert!(!interlaced.alpha);
        assert!(worst(&interlaced, 0..10) <= 1);
    }

    #[test]
    fn decodes_baseline_and_progressive_jpeg() {
        let base = read(BASE_JPEG);
        assert_eq!((base.width, base.height), (21, 13));
        assert!(worst(&base, 0..21) <= 12, "{}", worst(&base, 0..21));
        let progressive = read(PROGRESSIVE_JPEG);
        assert!(
            worst(&progressive, 0..21) <= 40,
            "{}",
            worst(&progressive, 0..21)
        );
    }

    #[test]
    fn refuses_other_formats() {
        assert!(decode(b"GIF89a").err().unwrap().contains("PNG and JPEG"));
    }
}
