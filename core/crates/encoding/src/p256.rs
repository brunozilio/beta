mod field;

use crate::sha256::sha256;
use field::{Field, Limbs, below, limbs};

const POINT: usize = 65;
const UNCOMPRESSED: u8 = 4;
const SEQUENCE: u8 = 0x30;
const INTEGER: u8 = 0x02;

const P: Limbs = [
    0xffff_ffff_ffff_ffff,
    0x0000_0000_ffff_ffff,
    0x0000_0000_0000_0000,
    0xffff_ffff_0000_0001,
];
const N: Limbs = [
    0xf3b9_cac2_fc63_2551,
    0xbce6_faad_a717_9e84,
    0xffff_ffff_ffff_ffff,
    0xffff_ffff_0000_0000,
];
const B: Limbs = [
    0x3bce_3c3e_27d2_604b,
    0x651d_06b0_cc53_b0f6,
    0xb3eb_bd55_7698_86bc,
    0x5ac6_35d8_aa3a_93e7,
];
const GX: Limbs = [
    0xf4a1_3945_d898_c296,
    0x7703_7d81_2deb_33a0,
    0xf8bc_e6e5_63a4_40f2,
    0x6b17_d1f2_e12c_4247,
];
const GY: Limbs = [
    0xcbb6_4068_37bf_51f5,
    0x2bce_3357_6b31_5ece,
    0x8ee7_eb4a_7c0f_9e16,
    0x4fe3_42e2_fe1a_7f9b,
];

#[derive(Clone, Copy)]
struct Point {
    x: Limbs,
    y: Limbs,
    z: Limbs,
}

struct Curve {
    p: Field,
}

impl Curve {
    fn point(&self, x: &Limbs, y: &Limbs) -> Point {
        Point {
            x: self.p.enter(x),
            y: self.p.enter(y),
            z: self.p.one(),
        }
    }

    fn holds(&self, point: &Point) -> bool {
        let p = &self.p;
        let cube = p.times(&p.times(&point.x, &point.x), &point.x);
        let three = p.plus(&p.plus(&point.x, &point.x), &point.x);
        let right = p.plus(&p.less(&cube, &three), &p.enter(&B));
        p.times(&point.y, &point.y) == right
    }

    fn doubled(&self, a: &Point) -> Point {
        let p = &self.p;
        let delta = p.times(&a.z, &a.z);
        let gamma = p.times(&a.y, &a.y);
        let beta = p.times(&a.x, &gamma);
        let spread = p.times(&p.less(&a.x, &delta), &p.plus(&a.x, &delta));
        let alpha = p.plus(&p.plus(&spread, &spread), &spread);
        let twice = p.plus(&beta, &beta);
        let four = p.plus(&twice, &twice);
        let x = p.less(&p.times(&alpha, &alpha), &p.plus(&four, &four));
        let sum = p.plus(&a.y, &a.z);
        let z = p.less(&p.less(&p.times(&sum, &sum), &gamma), &delta);
        let square = p.times(&gamma, &gamma);
        let double = p.plus(&square, &square);
        let quadruple = p.plus(&double, &double);
        let eight = p.plus(&quadruple, &quadruple);
        let y = p.less(&p.times(&alpha, &p.less(&four, &x)), &eight);
        Point { x, y, z }
    }

    fn added(&self, a: &Point, b: &Point) -> Point {
        let p = &self.p;
        if a.z == [0; 4] {
            return *b;
        }
        if b.z == [0; 4] {
            return *a;
        }
        let (za, zb) = (p.times(&a.z, &a.z), p.times(&b.z, &b.z));
        let (ua, ub) = (p.times(&a.x, &zb), p.times(&b.x, &za));
        let sa = p.times(&p.times(&a.y, &b.z), &zb);
        let sb = p.times(&p.times(&b.y, &a.z), &za);
        let (h, r) = (p.less(&ub, &ua), p.less(&sb, &sa));
        if h == [0; 4] {
            return match r == [0; 4] {
                true => self.doubled(a),
                false => self.nowhere(),
            };
        }
        let square = p.times(&h, &h);
        let cube = p.times(&square, &h);
        let v = p.times(&ua, &square);
        let x = p.less(&p.less(&p.times(&r, &r), &cube), &p.plus(&v, &v));
        let y = p.less(&p.times(&r, &p.less(&v, &x)), &p.times(&sa, &cube));
        let z = p.times(&p.times(&a.z, &b.z), &h);
        Point { x, y, z }
    }

    fn nowhere(&self) -> Point {
        let one = self.p.one();
        Point {
            x: one,
            y: one,
            z: [0; 4],
        }
    }

    fn summed(&self, (u, a): (&Limbs, &Point), (v, b): (&Limbs, &Point)) -> Point {
        let both = self.added(a, b);
        let mut sum = self.nowhere();
        for at in (0..256).rev() {
            sum = self.doubled(&sum);
            let bit = |scalar: &Limbs| scalar[at / 64] >> (at % 64) & 1 == 1;
            sum = match (bit(u), bit(v)) {
                (true, true) => self.added(&sum, &both),
                (true, false) => self.added(&sum, a),
                (false, true) => self.added(&sum, b),
                (false, false) => sum,
            };
        }
        sum
    }
}

fn curve() -> Curve {
    Curve { p: Field::new(P) }
}

fn read(key: &[u8]) -> Option<Point> {
    if key.len() != POINT || key[0] != UNCOMPRESSED {
        return None;
    }
    let (x, y) = (limbs(&key[1..33])?, limbs(&key[33..])?);
    if !below(&x, &P) || !below(&y, &P) {
        return None;
    }
    let curve = curve();
    let point = curve.point(&x, &y);
    curve.holds(&point).then_some(point)
}

pub fn is_key(key: &[u8]) -> bool {
    read(key).is_some()
}

fn part(tag: u8, bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let [found, length, rest @ ..] = bytes else {
        return None;
    };
    let length = usize::from(*length);
    (*found == tag && length < 0x80 && length <= rest.len()).then(|| rest.split_at(length))
}

fn scalar(bytes: &[u8]) -> Option<Limbs> {
    let digits = match bytes {
        [0, high, ..] if high & 0x80 != 0 => &bytes[1..],
        [0, ..] | [] => return None,
        [high, ..] if high & 0x80 != 0 => return None,
        _ => bytes,
    };
    let room = 32usize.checked_sub(digits.len())?;
    let mut whole = [0u8; 32];
    whole[room..].copy_from_slice(digits);
    limbs(&whole).filter(|value| *value != [0; 4] && below(value, &N))
}

fn signature(der: &[u8]) -> Option<(Limbs, Limbs)> {
    let (inside, []) = part(SEQUENCE, der)? else {
        return None;
    };
    let (r, rest) = part(INTEGER, inside)?;
    let (s, []) = part(INTEGER, rest)? else {
        return None;
    };
    Some((scalar(r)?, scalar(s)?))
}

pub fn signed(key: &[u8], message: &[u8], der: &[u8]) -> bool {
    checked(key, message, der).unwrap_or(false)
}

fn checked(key: &[u8], message: &[u8], der: &[u8]) -> Option<bool> {
    let point = read(key)?;
    let (r, s) = signature(der)?;
    let digest = limbs(&sha256(message))?;
    let n = Field::new(N);
    let inverse = n.inverse(&n.enter(&s));
    let u = n.leave(&n.times(&n.enter(&digest), &inverse));
    let v = n.leave(&n.times(&n.enter(&r), &inverse));
    let curve = curve();
    let base = curve.point(&GX, &GY);
    let sum = curve.summed((&u, &base), (&v, &point));
    if sum.z == [0; 4] {
        return Some(false);
    }
    let p = &curve.p;
    let back = p.inverse(&sum.z);
    let x = p.leave(&p.times(&sum.x, &p.times(&back, &back)));
    Some(n.leave(&n.enter(&x)) == r)
}

#[cfg(test)]
mod tests;
