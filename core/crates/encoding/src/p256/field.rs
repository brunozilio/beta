pub type Limbs = [u64; 4];

pub struct Field {
    modulus: Limbs,
    step: u64,
    square: Limbs,
}

pub fn limbs(bytes: &[u8]) -> Option<Limbs> {
    let whole: &[u8; 32] = bytes.try_into().ok()?;
    let mut out = [0u64; 4];
    for (slot, eight) in out.iter_mut().rev().zip(whole.as_chunks::<8>().0) {
        *slot = u64::from_be_bytes(*eight);
    }
    Some(out)
}

pub fn below(a: &Limbs, b: &Limbs) -> bool {
    a.iter().rev().lt(b.iter().rev())
}

fn sum(a: &Limbs, b: &Limbs) -> (Limbs, bool) {
    let mut out = [0u64; 4];
    let mut carry = false;
    for at in 0..4 {
        let (first, over) = a[at].overflowing_add(b[at]);
        let (second, again) = first.overflowing_add(u64::from(carry));
        out[at] = second;
        carry = over || again;
    }
    (out, carry)
}

fn difference(a: &Limbs, b: &Limbs) -> (Limbs, bool) {
    let mut out = [0u64; 4];
    let mut borrow = false;
    for at in 0..4 {
        let (first, under) = a[at].overflowing_sub(b[at]);
        let (second, again) = first.overflowing_sub(u64::from(borrow));
        out[at] = second;
        borrow = under || again;
    }
    (out, borrow)
}

fn wide(a: u64, b: u64, kept: u64, carry: u64) -> (u64, u64) {
    let whole = u128::from(a) * u128::from(b) + u128::from(kept) + u128::from(carry);
    (whole as u64, (whole >> 64) as u64)
}

impl Field {
    pub fn new(modulus: Limbs) -> Field {
        let mut inverse = 1u64;
        for _ in 0..6 {
            let error = modulus[0].wrapping_mul(inverse);
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(error));
        }
        let mut field = Field {
            modulus,
            step: inverse.wrapping_neg(),
            square: [1, 0, 0, 0],
        };
        for _ in 0..512 {
            field.square = field.plus(&field.square, &field.square);
        }
        field
    }

    pub fn plus(&self, a: &Limbs, b: &Limbs) -> Limbs {
        let (sum, carry) = sum(a, b);
        self.reduced(sum, carry)
    }

    pub fn less(&self, a: &Limbs, b: &Limbs) -> Limbs {
        let (difference, borrow) = difference(a, b);
        match borrow {
            true => sum(&difference, &self.modulus).0,
            false => difference,
        }
    }

    fn reduced(&self, value: Limbs, carry: bool) -> Limbs {
        match carry || !below(&value, &self.modulus) {
            true => difference(&value, &self.modulus).0,
            false => value,
        }
    }

    pub fn times(&self, a: &Limbs, b: &Limbs) -> Limbs {
        let mut kept = [0u64; 6];
        for digit in b {
            let mut carry = 0;
            for at in 0..4 {
                (kept[at], carry) = wide(a[at], *digit, kept[at], carry);
            }
            let (high, over) = kept[4].overflowing_add(carry);
            kept[4] = high;
            kept[5] = u64::from(over);
            let factor = kept[0].wrapping_mul(self.step);
            let (_, mut carry) = wide(factor, self.modulus[0], kept[0], 0);
            for at in 1..4 {
                (kept[at - 1], carry) = wide(factor, self.modulus[at], kept[at], carry);
            }
            let (high, over) = kept[4].overflowing_add(carry);
            kept[3] = high;
            kept[4] = kept[5] + u64::from(over);
        }
        self.reduced([kept[0], kept[1], kept[2], kept[3]], kept[4] != 0)
    }

    pub fn enter(&self, value: &Limbs) -> Limbs {
        self.times(value, &self.square)
    }

    pub fn leave(&self, value: &Limbs) -> Limbs {
        self.times(value, &[1, 0, 0, 0])
    }

    pub fn one(&self) -> Limbs {
        self.enter(&[1, 0, 0, 0])
    }

    pub fn inverse(&self, value: &Limbs) -> Limbs {
        let power = difference(&self.modulus, &[2, 0, 0, 0]).0;
        let mut out = self.one();
        for at in (0..256).rev() {
            out = self.times(&out, &out);
            if power[at / 64] >> (at % 64) & 1 == 1 {
                out = self.times(&out, value);
            }
        }
        out
    }
}
