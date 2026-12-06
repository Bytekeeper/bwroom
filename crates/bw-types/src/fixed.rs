use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// A number with 8 fractional bits. The game does no floating-point maths, because
/// results must be identical on every machine.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Fp8(pub i32);

impl Fp8 {
    pub const ZERO: Fp8 = Fp8(0);

    pub const fn integer(v: i32) -> Fp8 {
        Fp8(v.wrapping_shl(8))
    }
    pub const fn integer_part(self) -> i32 {
        self.0 >> 8
    }
    pub const fn fractional_part(self) -> i32 {
        self.0 & 0xff
    }
    pub const fn floor(self) -> Fp8 {
        Fp8::integer(self.integer_part())
    }
    pub const fn ceil(self) -> Fp8 {
        Fp8(self.0 + 0xff).floor()
    }
    pub const fn abs(self) -> Fp8 {
        Fp8(self.0.wrapping_abs())
    }
    /// Rounds towards negative infinity.
    pub const fn mul(self, n: Fp8) -> Fp8 {
        Fp8(((self.0 as i64 * n.0 as i64) >> 8) as i32)
    }
    /// Rounds towards zero.
    pub const fn div(self, n: Fp8) -> Fp8 {
        Fp8((((self.0 as i64) << 8) / n.0 as i64) as i32)
    }
    pub const fn mul_int(self, n: i32) -> Fp8 {
        Fp8(self.0.wrapping_mul(n))
    }
    /// Rounds towards zero.
    pub const fn div_int(self, n: i32) -> Fp8 {
        Fp8(self.0 / n)
    }
    /// a * b / c, rounding towards zero.
    pub const fn multiply_divide(a: Fp8, b: Fp8, c: Fp8) -> Fp8 {
        Fp8((a.0 as i64 * b.0 as i64 / c.0 as i64) as i32)
    }
    /// a / b * c, rounding towards zero.
    pub const fn divide_multiply(a: Fp8, b: Fp8, c: Fp8) -> Fp8 {
        Fp8(a.0 / b.0 * c.0)
    }
}

impl Add for Fp8 {
    type Output = Fp8;
    fn add(self, n: Fp8) -> Fp8 {
        Fp8(self.0.wrapping_add(n.0))
    }
}
impl Sub for Fp8 {
    type Output = Fp8;
    fn sub(self, n: Fp8) -> Fp8 {
        Fp8(self.0.wrapping_sub(n.0))
    }
}
impl AddAssign for Fp8 {
    fn add_assign(&mut self, n: Fp8) {
        *self = *self + n;
    }
}
impl SubAssign for Fp8 {
    fn sub_assign(&mut self, n: Fp8) {
        *self = *self - n;
    }
}
impl Neg for Fp8 {
    type Output = Fp8;
    fn neg(self) -> Fp8 {
        Fp8(self.0.wrapping_neg())
    }
}

/// A number with 1 fractional bit, used for supply: a zergling costs half a supply.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Fp1(pub i32);

impl Add for Fp1 {
    type Output = Fp1;
    fn add(self, n: Fp1) -> Fp1 {
        Fp1(self.0.wrapping_add(n.0))
    }
}
impl Sub for Fp1 {
    type Output = Fp1;
    fn sub(self, n: Fp1) -> Fp1 {
        Fp1(self.0.wrapping_sub(n.0))
    }
}

/// A heading: 256 steps make a full circle, and arithmetic wraps around at the circle's end.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Direction(pub i8);

impl Add for Direction {
    type Output = Direction;
    fn add(self, n: Direction) -> Direction {
        Direction(self.0.wrapping_add(n.0))
    }
}
impl Sub for Direction {
    type Output = Direction;
    fn sub(self, n: Direction) -> Direction {
        Direction(self.0.wrapping_sub(n.0))
    }
}
impl Neg for Direction {
    type Output = Direction;
    fn neg(self) -> Direction {
        Direction(self.0.wrapping_neg())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Xy {
    pub x: i32,
    pub y: i32,
}

impl Xy {
    pub const fn new(x: i32, y: i32) -> Xy {
        Xy { x, y }
    }
}

impl Add for Xy {
    type Output = Xy;
    fn add(self, n: Xy) -> Xy {
        Xy::new(self.x.wrapping_add(n.x), self.y.wrapping_add(n.y))
    }
}
impl Sub for Xy {
    type Output = Xy;
    fn sub(self, n: Xy) -> Xy {
        Xy::new(self.x.wrapping_sub(n.x), self.y.wrapping_sub(n.y))
    }
}
impl AddAssign for Xy {
    fn add_assign(&mut self, n: Xy) {
        *self = *self + n;
    }
}
impl SubAssign for Xy {
    fn sub_assign(&mut self, n: Xy) {
        *self = *self - n;
    }
}
impl Neg for Xy {
    type Output = Xy;
    fn neg(self) -> Xy {
        Xy::new(self.x.wrapping_neg(), self.y.wrapping_neg())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct XyFp8 {
    pub x: Fp8,
    pub y: Fp8,
}

impl XyFp8 {
    pub const fn new(x: Fp8, y: Fp8) -> XyFp8 {
        XyFp8 { x, y }
    }
}
impl Add for XyFp8 {
    type Output = XyFp8;
    fn add(self, n: XyFp8) -> XyFp8 {
        XyFp8::new(self.x + n.x, self.y + n.y)
    }
}
impl Sub for XyFp8 {
    type Output = XyFp8;
    fn sub(self, n: XyFp8) -> XyFp8 {
        XyFp8::new(self.x - n.x, self.y - n.y)
    }
}
impl AddAssign for XyFp8 {
    fn add_assign(&mut self, n: XyFp8) {
        *self = *self + n;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub from: Xy,
    pub to: Xy,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiply_rounds_down_and_divide_rounds_towards_zero() {
        assert_eq!(Fp8(-1).mul(Fp8(1)), Fp8(-1)); // -1/65536 rounds down to -1/256
        assert_eq!(Fp8(-1).div(Fp8::integer(2)), Fp8(0));
        assert_eq!(Fp8(-3).div_int(2), Fp8(-1));
        assert_eq!(Fp8::multiply_divide(Fp8(-3), Fp8(1), Fp8(2)), Fp8(-1));
    }

    #[test]
    fn floor_and_ceil_of_negative_numbers() {
        assert_eq!(Fp8(-1).floor(), Fp8::integer(-1));
        assert_eq!(Fp8(-1).ceil(), Fp8(0));
        assert_eq!(Fp8(1).ceil(), Fp8::integer(1));
    }

    #[test]
    fn direction_wraps_around_the_circle() {
        assert_eq!(Direction(127) + Direction(1), Direction(-128));
    }
}
