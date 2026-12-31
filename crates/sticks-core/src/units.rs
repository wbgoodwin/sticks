//! Lengths stored as integers of a fine base unit, so repeated additions never
//! drift the way floating-point inches would.
//!
//! The base unit is 1/8128 of an inch, which is also 1/320 of a millimeter.
//! 8128 is 64 x 127, so every 1/64" step and every 0.1 mm step is a whole
//! number of units: 23/32" plywood, a 1/16" framing mark, the 32 mm system
//! and a 42 mm slide deduction are all exact.
//!
//! Framing still works on the 1/16" grid a tape reads. [`Length::mul_div`],
//! [`Length::from_inches_f64`] and [`Length::sixteenths`] round to it, so a
//! shed frames to the same sixteenth it always did. Cabinet and sheet work
//! uses [`Length::units`], [`Length::mul_div_fine`] and [`Length::mm_tenths`].
//!
//! Project files store lengths as text, so files saved before the change
//! load unchanged and save back the same.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Base units per inch: 64 x 127, so 1/64" and 0.1 mm are both whole.
pub const UNITS_PER_INCH: i64 = 8128;
/// Base units per foot.
pub const UNITS_PER_FOOT: i64 = UNITS_PER_INCH * 12;
/// Base units per millimeter.
pub const UNITS_PER_MM: i64 = 320;
/// Base units per sixteenth of an inch, the framing grid.
pub const UNITS_PER_SIXTEENTH: i64 = UNITS_PER_INCH / 16;
/// Base units per sixty-fourth of an inch, the finest inch fraction shown.
pub const UNITS_PER_SIXTY_FOURTH: i64 = UNITS_PER_INCH / 64;
/// Sixteenths of an inch per inch. Kept for code that counts in sixteenths.
pub const PER_INCH: i64 = 16;
/// Sixteenths of an inch per foot. Kept for code that counts in sixteenths.
pub const PER_FOOT: i64 = PER_INCH * 12;

/// A length in base units of 1/8128" (1/320 mm).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Length(i64);

/// `n / d` rounded to the nearest whole, halves away from zero.
const fn div_round(n: i128, d: i128) -> i128 {
    let q = n / d;
    let r = n % d;
    if r.abs() * 2 >= d.abs() {
        q + if (n < 0) != (d < 0) { -1 } else { 1 }
    } else {
        q
    }
}

impl Length {
    pub const ZERO: Length = Length(0);

    /// A length in base units (1/8128").
    pub const fn from_units(n: i64) -> Self {
        Length(n)
    }

    pub const fn from_sixteenths(n: i64) -> Self {
        Length(n * UNITS_PER_SIXTEENTH)
    }

    pub const fn from_sixty_fourths(n: i64) -> Self {
        Length(n * UNITS_PER_SIXTY_FOURTH)
    }

    pub const fn inches(n: i64) -> Self {
        Length(n * UNITS_PER_INCH)
    }

    pub const fn feet(n: i64) -> Self {
        Length(n * UNITS_PER_FOOT)
    }

    /// Whole millimeters, exact.
    pub const fn mm(n: i64) -> Self {
        Length(n * UNITS_PER_MM)
    }

    /// Tenths of a millimeter, exact: `Length::mm_tenths(185)` is 18.5 mm.
    pub const fn mm_tenths(n: i64) -> Self {
        Length(n * (UNITS_PER_MM / 10))
    }

    /// The length in base units (1/8128").
    pub const fn units(self) -> i64 {
        self.0
    }

    /// The length in sixteenths of an inch, rounded to the nearest one
    /// (halves away from zero). Exact for anything on the framing grid; see
    /// [`Length::is_on_sixteenths`].
    pub const fn sixteenths(self) -> i64 {
        div_round(self.0 as i128, UNITS_PER_SIXTEENTH as i128) as i64
    }

    /// Whether the length is a whole number of sixteenths of an inch.
    pub const fn is_on_sixteenths(self) -> bool {
        self.0 % UNITS_PER_SIXTEENTH == 0
    }

    /// Length in decimal inches, for display and geometry only.
    pub fn as_inches_f64(self) -> f64 {
        self.0 as f64 / UNITS_PER_INCH as f64
    }

    /// Length in decimal millimeters, for display and geometry only.
    pub fn as_mm_f64(self) -> f64 {
        self.0 as f64 / UNITS_PER_MM as f64
    }

    pub const fn abs(self) -> Self {
        Length(self.0.abs())
    }

    /// The nearest sixteenth to a length in decimal inches. For lengths that
    /// come out of trigonometry, such as a rafter on a pitch.
    pub fn from_inches_f64(inches: f64) -> Self {
        Length::from_sixteenths((inches * PER_INCH as f64).round() as i64)
    }

    /// The nearest base unit to a length in decimal inches.
    pub fn from_inches_f64_fine(inches: f64) -> Self {
        Length((inches * UNITS_PER_INCH as f64).round() as i64)
    }

    /// `self * num / den`, rounded to the nearest sixteenth (halves away from
    /// zero), the grid framing is laid out on. Exact for rational ratios such
    /// as a roof pitch.
    pub fn mul_div(self, num: i64, den: i64) -> Self {
        let n = self.0 as i128 * num as i128;
        let d = den as i128 * UNITS_PER_SIXTEENTH as i128;
        Length::from_sixteenths(div_round(n, d) as i64)
    }

    /// `self * num / den`, rounded to the nearest base unit (halves away
    /// from zero). For cabinet and sheet work, where 1/16" is too coarse.
    pub fn mul_div_fine(self, num: i64, den: i64) -> Self {
        Length(div_round(self.0 as i128 * num as i128, den as i128) as i64)
    }

    /// How you'd read it off a tape: inches under 10' (`92-5/8"`), feet and
    /// inches beyond (`18'`, `10' 3-1/2"`).
    pub fn to_tape_string(self) -> String {
        if self.abs() < Length::feet(10) {
            format!("{self:#}")
        } else {
            self.to_string()
        }
    }
}

impl Add for Length {
    type Output = Length;
    fn add(self, rhs: Length) -> Length {
        Length(self.0 + rhs.0)
    }
}

impl AddAssign for Length {
    fn add_assign(&mut self, rhs: Length) {
        self.0 += rhs.0;
    }
}

impl Sub for Length {
    type Output = Length;
    fn sub(self, rhs: Length) -> Length {
        Length(self.0 - rhs.0)
    }
}

impl SubAssign for Length {
    fn sub_assign(&mut self, rhs: Length) {
        self.0 -= rhs.0;
    }
}

impl Neg for Length {
    type Output = Length;
    fn neg(self) -> Length {
        Length(-self.0)
    }
}

impl Mul<i64> for Length {
    type Output = Length;
    fn mul(self, rhs: i64) -> Length {
        Length(self.0 * rhs)
    }
}

impl Sum for Length {
    fn sum<I: Iterator<Item = Length>>(iter: I) -> Length {
        iter.fold(Length::ZERO, Add::add)
    }
}

/// Formats as feet and inches with a reduced fraction, e.g. `10' 3-1/2"`.
/// Use the alternate form (`{:#}`) for inches only, e.g. `92-5/8"`.
/// Fractions go down to 1/64". A length that isn't a whole sixty-fourth,
/// such as 32 mm, is written exactly in millimeters (`32 mm`), so the text
/// always reads back to the same length.
impl fmt::Display for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 % UNITS_PER_SIXTY_FOURTH != 0 {
            return write!(f, "{} mm", mm_text(self.0));
        }
        let sign = if self.0 < 0 { "-" } else { "" };
        let total = self.0.unsigned_abs() as i64 / UNITS_PER_SIXTY_FOURTH;
        let per_inch = 64;
        let (feet, rest) = if f.alternate() {
            (0, total)
        } else {
            (total / (per_inch * 12), total % (per_inch * 12))
        };
        let inches = rest / per_inch;
        let mut num = rest % per_inch;
        let mut den = per_inch;
        while num != 0 && num % 2 == 0 {
            num /= 2;
            den /= 2;
        }
        let frac = (num != 0).then(|| format!("{num}/{den}"));

        write!(f, "{sign}")?;
        if feet != 0 {
            write!(f, "{feet}'")?;
            if inches == 0 && frac.is_none() {
                return Ok(());
            }
            write!(f, " ")?;
        }
        match (inches, frac) {
            (0, Some(fr)) => write!(f, "{fr}\""),
            (i, Some(fr)) => write!(f, "{i}-{fr}\""),
            (i, None) => write!(f, "{i}\""),
        }
    }
}

/// Base units as exact decimal millimeters, trailing zeros dropped. 1/320 mm
/// is 0.003125 mm, so six places always suffice.
fn mm_text(units: i64) -> String {
    let sign = if units < 0 { "-" } else { "" };
    let u = units.unsigned_abs();
    // millionths of a millimeter: units * 1_000_000 / 320 = units * 3125
    let micro = u * 3125;
    let whole = micro / 1_000_000;
    let frac = micro % 1_000_000;
    if frac == 0 {
        format!("{sign}{whole}")
    } else {
        let digits = format!("{frac:06}");
        format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("can't read {input:?} as a length: {reason}")]
pub struct ParseLengthError {
    pub input: String,
    pub reason: &'static str,
}

/// Parses builder notation: `10'`, `10' 3-1/2"`, `10'3.5"`, `92 5/8`, `5/8"`,
/// `23/32"`, `3.25`. A bare number is inches. Millimeters take an `mm`
/// suffix: `32 mm`, `18.5mm`. Inch values must land on a whole base unit,
/// which every fraction down to 1/64" does; millimeters must land on a
/// whole 1/320 mm.
impl FromStr for Length {
    type Err = ParseLengthError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let err = |reason| ParseLengthError {
            input: input.to_string(),
            reason,
        };
        let s = input.trim();
        let (negative, s) = match s.strip_prefix('-') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, s),
        };
        if s.is_empty() {
            return Err(err("it is empty"));
        }

        if let Some(mm) = s.strip_suffix("mm") {
            let mm = mm.trim();
            if mm.is_empty() {
                return Err(err("no number before mm"));
            }
            let total = parse_decimal(mm, UNITS_PER_MM)
                .ok_or_else(|| err("bad millimeter value, or finer than 1/320 mm"))?;
            return Ok(Length(if negative { -total } else { total }));
        }

        let (feet_part, inch_part) = match s.find('\'') {
            Some(i) => (Some(&s[..i]), &s[i + 1..]),
            None => (None, s),
        };

        let mut total = 0i64;
        if let Some(ft) = feet_part {
            if ft.trim().is_empty() {
                return Err(err("no number before the foot mark"));
            }
            total +=
                parse_amount(ft.trim(), UNITS_PER_FOOT).ok_or_else(|| err("bad feet value"))?;
        }

        let inch_part = inch_part.trim().trim_start_matches('-').trim();
        let inch_part = inch_part
            .strip_suffix('"')
            .or_else(|| inch_part.strip_suffix("in"))
            .unwrap_or(inch_part)
            .trim();
        if !inch_part.is_empty() {
            total +=
                parse_amount(inch_part, UNITS_PER_INCH).ok_or_else(|| err("bad inch value"))?;
        } else if feet_part.is_none() {
            return Err(err("no number found"));
        }

        Ok(Length(if negative { -total } else { total }))
    }
}

/// Parses `3`, `3.5`, `3-1/2`, `3 1/2` or `1/2` in units of `scale` base
/// units. Returns `None` unless the result is a whole base unit.
fn parse_amount(s: &str, scale: i64) -> Option<i64> {
    if s.is_empty() {
        return Some(0);
    }
    let (whole, frac) = match s.find('/') {
        None => (s, None),
        Some(_) => match s.rfind(['-', ' ']) {
            Some(i) => (s[..i].trim(), Some(s[i + 1..].trim())),
            None => ("", Some(s)),
        },
    };

    let mut total = 0i64;
    if !whole.is_empty() {
        total += parse_decimal(whole, scale)?;
    }
    if let Some(frac) = frac {
        let (n, d) = frac.split_once('/')?;
        let n: i64 = n.trim().parse().ok()?;
        let d: i64 = d.trim().parse().ok()?;
        if d <= 0 || n < 0 || (n.checked_mul(scale)?) % d != 0 {
            return None;
        }
        total += n * scale / d;
    }
    Some(total)
}

fn parse_decimal(s: &str, scale: i64) -> Option<i64> {
    if !s.chars().all(|c| c.is_ascii_digit() || c == '.') || s == "." {
        return None;
    }
    let (int, dec) = s.split_once('.').unwrap_or((s, ""));
    let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let mut total = int.checked_mul(scale)?;
    if !dec.is_empty() {
        let den = 10i64.checked_pow(dec.len() as u32)?;
        let num: i64 = dec.parse().ok()?;
        let scaled = (num as i128) * (scale as i128);
        if scaled % den as i128 != 0 {
            return None;
        }
        total += (scaled / den as i128) as i64;
    }
    Some(total)
}

impl schemars::JsonSchema for Length {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Length".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A length in builder notation: feet with ', inches with \", fractions to the sixteenth, like \"12'\", \"7' 3\\\"\", \"38-1/2\\\"\" or \"3/4\\\"\".",
            "examples": ["12'", "7' 3\"", "38-1/2\"", "3/4\""]
        })
    }
}

/// Project files store lengths as strings in builder notation (or exact
/// millimeters); plain numbers are read as inches.
impl Serialize for Length {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Length {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Text(String),
            Int(i64),
            Float(f64),
        }
        match Raw::deserialize(d)? {
            Raw::Text(s) => s.parse().map_err(serde::de::Error::custom),
            Raw::Int(i) => Ok(Length::inches(i)),
            Raw::Float(x) => {
                let n = x * UNITS_PER_INCH as f64;
                if (n - n.round()).abs() > 1e-6 {
                    return Err(serde::de::Error::custom(format!(
                        "{x} inches is finer than Sticks can hold; write it as a fraction"
                    )));
                }
                Ok(Length(n.round() as i64))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn p(s: &str) -> Length {
        s.parse().unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn mul_div_rounds_to_the_nearest_sixteenth() {
        // 164-1/2" of run at 3:12 drops 41-1/8".
        assert_eq!(p("164-1/2").mul_div(3, 12), p("41-1/8"));
        assert_eq!(
            Length::from_sixteenths(5).mul_div(1, 2),
            Length::from_sixteenths(3)
        );
        assert_eq!(
            Length::from_sixteenths(-5).mul_div(1, 2),
            Length::from_sixteenths(-3)
        );
        assert_eq!(
            Length::from_sixteenths(4).mul_div(1, 3),
            Length::from_sixteenths(1)
        );
        assert_eq!(Length::from_inches_f64(197.904), p("197-7/8"));
    }

    #[test]
    fn parses_builder_notation() {
        assert_eq!(
            p("10' 3-1/2\""),
            Length::from_sixteenths(10 * 192 + 3 * 16 + 8)
        );
        assert_eq!(p("10'3-1/2\""), p("10' 3 1/2"));
        assert_eq!(p("10'"), Length::feet(10));
        assert_eq!(p("92-5/8\""), Length::from_sixteenths(92 * 16 + 10));
        assert_eq!(p("92 5/8"), p("92-5/8\""));
        assert_eq!(p("5/8\""), Length::from_sixteenths(10));
        assert_eq!(p("3.5"), Length::from_sixteenths(56));
        assert_eq!(p("1.5in"), Length::from_sixteenths(24));
        assert_eq!(p("8' 0\""), Length::feet(8));
        assert_eq!(p("1/2'"), Length::inches(6));
        assert_eq!(p("-1/8"), Length::from_sixteenths(-2));
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "", "abc", "1/3", "1/128", "3.01", "1/0", "'", "10' x", "1.2.3", "mm", "0.001mm",
        ] {
            assert!(bad.parse::<Length>().is_err(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn displays_reduced_fractions() {
        assert_eq!(p("10' 3-1/2\"").to_string(), "10' 3-1/2\"");
        assert_eq!(Length::feet(8).to_string(), "8'");
        assert_eq!(p("92-5/8").to_string(), "7' 8-5/8\"");
        assert_eq!(format!("{:#}", p("92-5/8")), "92-5/8\"");
        assert_eq!(p("1/8").to_string(), "1/8\"");
        assert_eq!(Length::ZERO.to_string(), "0\"");
        assert_eq!((-p("1-1/4")).to_string(), "-1-1/4\"");
    }

    #[test]
    fn tape_strings() {
        assert_eq!(p("92-5/8").to_tape_string(), "92-5/8\"");
        assert_eq!(p("115-1/2").to_tape_string(), "115-1/2\"");
        assert_eq!(p("18'").to_tape_string(), "18'");
    }

    #[test]
    fn sums_without_drift() {
        let kerf = p("1/8");
        let total: Length = std::iter::repeat_n(kerf, 1000).sum();
        assert_eq!(total, Length::inches(125));
    }

    #[test]
    fn plywood_and_metric_sizes_are_exact() {
        // 3/4" plywood is really 23/32"; two sheets glued up are 1-7/16".
        let ply = p("23/32\"");
        assert_eq!(ply, Length::from_sixty_fourths(46));
        assert_eq!(ply.to_string(), "23/32\"");
        assert_eq!((ply * 2).to_string(), "1-7/16\"");
        assert!(!ply.is_on_sixteenths());
        // The 32 mm system and a Blum slide's 42 mm deduction.
        assert_eq!(p("32 mm"), Length::mm(32));
        assert_eq!(p("37mm") + p("32mm") * 3, Length::mm(133));
        assert_eq!(Length::mm(32).to_string(), "32 mm");
        assert_eq!(p("18.5 mm"), Length::mm_tenths(185));
        assert_eq!(Length::mm_tenths(185).to_string(), "18.5 mm");
        assert_eq!(p("-1.25 mm").to_string(), "-1.25 mm");
        // An inch is 25.4 mm, so a whole inch in mm reads back in inches.
        assert_eq!(p("25.4mm"), Length::inches(1));
        assert_eq!(p("25.4mm").to_string(), "1\"");
        assert!((Length::mm(42).as_inches_f64() - 1.653_543).abs() < 1e-6);
        assert!((p("23/32").as_mm_f64() - 18.256_25).abs() < 1e-9);
    }

    #[test]
    fn framing_rounding_stays_on_sixteenths() {
        // 23/32" is 11.5 sixteenths; framing code sees 12 (halves away from 0).
        assert_eq!(p("23/32").sixteenths(), 12);
        assert_eq!((-p("23/32")).sixteenths(), -12);
        assert_eq!(p("3-1/2").sixteenths(), 56);
        assert_eq!(p("23/32").mul_div(1, 1), p("3/4"));
        assert_eq!(p("23/32").mul_div_fine(1, 2), p("23/64"));
        assert_eq!(Length::mm(32).mul_div_fine(3, 1), Length::mm(96));
        assert_eq!(Length::from_inches_f64_fine(0.71875), p("23/32"));
        assert_eq!(
            Length::from_units(1).mul_div_fine(1, 2),
            Length::from_units(1)
        );
    }

    #[test]
    fn old_project_numbers_still_read() {
        #[derive(Deserialize)]
        struct T {
            a: Length,
            b: Length,
            c: Length,
        }
        let t: T = toml::from_str("a = 92\nb = 3.5\nc = \"10' 3-1/2\\\"\"").unwrap();
        assert_eq!(t.a, Length::inches(92));
        assert_eq!(t.b, p("3-1/2"));
        assert_eq!(t.c, p("10' 3-1/2"));
        assert!(toml::from_str::<T>("a = 3.3\nb = 1\nc = 1").is_err());
    }

    proptest! {
        #[test]
        fn display_round_trips(n in -100_000i64..100_000) {
            let len = Length::from_sixteenths(n);
            prop_assert_eq!(len.to_string().parse::<Length>().unwrap(), len);
            prop_assert_eq!(format!("{len:#}").parse::<Length>().unwrap(), len);
        }

        #[test]
        fn display_round_trips_every_unit(n in -10_000_000_000i64..10_000_000_000) {
            let len = Length::from_units(n);
            prop_assert_eq!(len.to_string().parse::<Length>().unwrap(), len);
            prop_assert_eq!(format!("{len:#}").parse::<Length>().unwrap(), len);
        }

        #[test]
        fn mul_div_matches_the_old_sixteenth_math(s in -100_000i64..100_000, num in -50i64..50, den in 1i64..50) {
            // The rule before the finer unit, on whole sixteenths.
            let n = s as i128 * num as i128;
            let d = den as i128;
            let q = n / d;
            let r = n % d;
            let old = if r.abs() * 2 >= d.abs() { q + if (n < 0) != (d < 0) { -1 } else { 1 } } else { q };
            prop_assert_eq!(Length::from_sixteenths(s).mul_div(num, den), Length::from_sixteenths(old as i64));
        }
    }
}
