//! Typographic units and conversions.
//!
//! The internal layout unit of `quildoc` is the typographic point (`Pt`), where
//! `1 pt = 1/72 inch`. All conversions from OOXML units (twips, half-points,
//! EMUs) and physical units (millimeters, inches) are centralized here.

use std::fmt;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// Points per inch (`72.0`).
pub const POINTS_PER_INCH: f32 = 72.0;

/// Millimeters per inch (`25.4`).
pub const MM_PER_INCH: f32 = 25.4;

/// Twips (twentieths of a point) per typographic point (`20.0`).
pub const TWIPS_PER_POINT: f32 = 20.0;

/// English Metric Units (EMUs) per typographic point (`12_700.0`).
pub const EMUS_PER_POINT: f64 = 12_700.0;

/// A length expressed in typographic points (`1 pt = 1/72 inch`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pt(pub f32);

impl Pt {
    /// Zero points.
    pub const ZERO: Self = Self(0.0);

    /// Creates a new [`Pt`] value.
    pub const fn new(value: f32) -> Self {
        Self(value)
    }

    /// Returns the raw `f32` value in points.
    pub const fn get(self) -> f32 {
        self.0
    }

    /// Returns `true` if the value is finite (neither `NaN` nor infinite).
    pub const fn is_finite(self) -> bool {
        self.0.is_finite()
    }

    /// Returns `true` if the value is finite and strictly greater than zero.
    pub fn is_positive(self) -> bool {
        self.0.is_finite() && self.0 > 0.0
    }

    /// Returns `true` if the value is finite and greater than or equal to zero.
    pub fn is_non_negative(self) -> bool {
        self.0.is_finite() && self.0 >= 0.0
    }

    /// Converts inches to points (`1 in = 72 pt`).
    pub fn from_inches(inches: f32) -> Self {
        Self(inches * POINTS_PER_INCH)
    }

    /// Converts points to inches.
    pub fn to_inches(self) -> f32 {
        self.0 / POINTS_PER_INCH
    }

    /// Converts millimeters to points (`25.4 mm = 72 pt`).
    pub fn from_mm(mm: f32) -> Self {
        Self(mm * (POINTS_PER_INCH / MM_PER_INCH))
    }

    /// Converts points to millimeters.
    pub fn to_mm(self) -> f32 {
        self.0 * (MM_PER_INCH / POINTS_PER_INCH)
    }

    /// Converts OOXML twips (`1/20 pt`) to points.
    pub fn from_twips(twips: i32) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self(twips as f32 / TWIPS_PER_POINT)
    }

    /// Converts points to OOXML twips, rounded to the nearest integer.
    pub fn to_twips(self) -> i32 {
        #[allow(clippy::cast_possible_truncation)]
        {
            (self.0 * TWIPS_PER_POINT).round() as i32
        }
    }

    /// Converts OOXML half-points (`1/2 pt`, used for font sizes in `w:sz`) to points.
    pub fn from_half_points(half_points: u32) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self(half_points as f32 / 2.0)
    }

    /// Converts points to OOXML half-points, rounded to the nearest unsigned integer.
    pub fn to_half_points(self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            (self.0.max(0.0) * 2.0).round() as u32
        }
    }

    /// Converts OOXML EMUs (`12_700 EMU = 1 pt`) to points.
    pub fn from_emus(emus: i64) -> Self {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        Self((emus as f64 / EMUS_PER_POINT) as f32)
    }

    /// Converts points to OOXML EMUs, rounded to the nearest integer.
    pub fn to_emus(self) -> i64 {
        #[allow(clippy::cast_possible_truncation)]
        {
            (f64::from(self.0) * EMUS_PER_POINT).round() as i64
        }
    }
}

impl fmt::Display for Pt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}pt", self.0)
    }
}

impl Add for Pt {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0 + rhs.0)
    }
}

impl AddAssign for Pt {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl Sub for Pt {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0 - rhs.0)
    }
}

impl SubAssign for Pt {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}

impl Neg for Pt {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self(-self.0)
    }
}

impl Mul<f32> for Pt {
    type Output = Self;

    fn mul(self, rhs: f32) -> Self::Output {
        Self(self.0 * rhs)
    }
}

impl From<f32> for Pt {
    fn from(value: f32) -> Self {
        Self(value)
    }
}

impl From<u16> for Pt {
    fn from(value: u16) -> Self {
        Self(f32::from(value))
    }
}

impl From<i16> for Pt {
    fn from(value: i16) -> Self {
        Self(f32::from(value))
    }
}

impl From<u8> for Pt {
    fn from(value: u8) -> Self {
        Self(f32::from(value))
    }
}
