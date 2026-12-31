//! Dimensional lumber sizes and the members a frame is built from.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::units::Length;

/// A nominal lumber size such as 2x4, or 5/4x6 decking. Actual dimensions
/// follow the US dimensional-lumber convention (2x4 is 1-1/2" x 3-1/2", 5/4
/// decking is 1" thick).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Nominal {
    /// Nominal thickness in quarter inches, so 5/4 decking fits: 2x4 is 8.
    thickness_q: u8,
    pub width: u8,
}

impl Nominal {
    /// A size in whole nominal inches, like `Nominal::new(2, 4)`.
    pub const fn new(thickness: u8, width: u8) -> Self {
        Nominal {
            thickness_q: thickness * 4,
            width,
        }
    }

    /// The same thickness at another nominal width.
    pub const fn with_width(self, width: u8) -> Self {
        Nominal { width, ..self }
    }

    /// Actual (dressed) thickness.
    pub fn actual_thickness(self) -> Length {
        match self.thickness_q {
            5 => Length::inches(1),           // 5/4 decking
            6 => Length::from_sixteenths(20), // 6/4: 1-1/4"
            q => actual(q / 4),
        }
    }

    /// Actual (dressed) width.
    pub fn actual_width(self) -> Length {
        actual(self.width)
    }
}

fn actual(nominal: u8) -> Length {
    match nominal {
        1 => Length::from_sixteenths(12), // 3/4"
        n @ 2..=7 => Length::inches(n as i64) - Length::from_sixteenths(8), // minus 1/2"
        n => Length::inches(n as i64) - Length::from_sixteenths(12), // minus 3/4"
    }
}

impl fmt::Display for Nominal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.thickness_q.is_multiple_of(4) {
            write!(f, "{}x{}", self.thickness_q / 4, self.width)
        } else {
            write!(f, "{}/4x{}", self.thickness_q, self.width)
        }
    }
}

/// Sizes the schema offers. Project files may name others; these are the
/// ones a builder finds at the yard.
pub const COMMON_SIZES: [&str; 20] = [
    "1x4", "1x6", "1x8", "1x10", "1x12", "5/4x4", "5/4x6", "2x3", "2x4", "2x6", "2x8", "2x10",
    "2x12", "4x4", "4x6", "4x8", "4x10", "4x12", "6x6", "6x8",
];

impl schemars::JsonSchema for Nominal {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Nominal".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A nominal lumber size, thickness by width, like \"2x6\". 5/4 sizes are decking.",
            "enum": COMMON_SIZES
        })
    }
}

impl FromStr for Nominal {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (t, w) = s
            .trim()
            .split_once(['x', 'X'])
            .ok_or_else(|| format!("{s:?} is not a lumber size like 2x4"))?;
        let bad = || format!("{s:?} is not a lumber size like 2x4");
        let parse = |v: &str| {
            v.trim()
                .parse::<u8>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(bad)
        };
        let thickness_q = match t.trim() {
            "5/4" => 5,
            "6/4" => 6,
            t => parse(t)?.checked_mul(4).ok_or_else(bad)?,
        };
        Ok(Nominal {
            thickness_q,
            width: parse(w)?,
        })
    }
}

impl TryFrom<String> for Nominal {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Nominal> for String {
    fn from(n: Nominal) -> String {
        n.to_string()
    }
}

/// What a member does in the frame. Drives labels, BOM grouping and views.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    BottomPlate,
    TopPlate,
    CapPlate,
    Stud,
    KingStud,
    JackStud,
    Cripple,
    Header,
    Sill,
    Blocking,
    RimJoist,
    Joist,
    Beam,
    Skid,
    Ledger,
    Rafter,
    Fascia,
    Post,
    Ridge,
    CollarTie,
    GableStud,
    Decking,
    /// A post holding up a guard or a stair rail.
    GuardPost,
    /// A level or sloped rail between guard posts.
    Rail,
    Baluster,
    /// A cut stair stringer.
    Stringer,
    Tread,
    /// A board closing the gap under a tread.
    Riser,
    /// A graspable rail beside a stair.
    Handrail,
}

impl MemberKind {
    /// Plain-English name for tables and labels, e.g. `king stud`.
    pub fn name(self) -> &'static str {
        match self {
            MemberKind::BottomPlate => "bottom plate",
            MemberKind::TopPlate => "top plate",
            MemberKind::CapPlate => "cap plate",
            MemberKind::Stud => "stud",
            MemberKind::KingStud => "king stud",
            MemberKind::JackStud => "jack stud",
            MemberKind::Cripple => "cripple",
            MemberKind::Header => "header",
            MemberKind::Sill => "sill",
            MemberKind::Blocking => "blocking",
            MemberKind::RimJoist => "rim joist",
            MemberKind::Joist => "joist",
            MemberKind::Beam => "beam",
            MemberKind::Skid => "skid",
            MemberKind::Ledger => "ledger",
            MemberKind::Rafter => "rafter",
            MemberKind::Fascia => "fascia",
            MemberKind::Post => "post",
            MemberKind::Ridge => "ridge board",
            MemberKind::CollarTie => "collar tie",
            MemberKind::GableStud => "gable stud",
            MemberKind::Decking => "decking",
            MemberKind::GuardPost => "guard post",
            MemberKind::Rail => "rail",
            MemberKind::Baluster => "baluster",
            MemberKind::Stringer => "stringer",
            MemberKind::Tread => "tread",
            MemberKind::Riser => "riser",
            MemberKind::Handrail => "handrail",
        }
    }
}

/// How a member's ends are cut, or a notch cut into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cut {
    #[default]
    Square,
    /// Angled end, in tenths of a degree from square.
    Angled { tenths_of_degree: i32 },
    /// The notch where a rafter sits on a wall plate: a level seat cut and a
    /// plumb heel cut. `heel_at` is measured along the rafter's bottom edge
    /// from its upper end to the heel.
    Birdsmouth {
        seat: Length,
        heel: Length,
        heel_at: Length,
    },
    /// A rafter end cut plumb (vertical once the rafter is in place), in
    /// tenths of a degree from square.
    Plumb { tenths_of_degree: i32 },
}

impl Cut {
    /// How the cut reads on a cut list, e.g. `plumb 14.0°`.
    pub fn describe(&self) -> String {
        let degrees = |t: i32| format!("{}.{}°", t / 10, (t % 10).abs());
        match *self {
            Cut::Square => "square".to_string(),
            Cut::Angled { tenths_of_degree } => format!("angled {}", degrees(tenths_of_degree)),
            Cut::Plumb { tenths_of_degree } => format!("plumb {}", degrees(tenths_of_degree)),
            Cut::Birdsmouth {
                seat,
                heel,
                heel_at,
            } => format!("birdsmouth {seat:#} seat, {heel:#} heel at {heel_at:#}"),
        }
    }
}

/// Tenths of a degree in the angle whose tangent is `rise / run`.
pub fn tenths_of_degree(rise: Length, run: Length) -> i32 {
    (rise.as_inches_f64().atan2(run.as_inches_f64()).to_degrees() * 10.0).round() as i32
}

/// Stock lengths assumed for a size the project lists no stock for.
pub const DEFAULT_STOCK_FEET: [i64; 5] = [8, 10, 12, 14, 16];

/// The longest piece of `size` the lumber yard can supply in one board, once
/// `end_trim` comes off.
pub fn longest_board(stock: &[crate::Stock], size: Nominal, end_trim: Length) -> Length {
    let longest = match stock.iter().find(|s| s.size == size) {
        Some(s) => s.lengths.iter().copied().max().unwrap_or(Length::ZERO),
        None => Length::feet(DEFAULT_STOCK_FEET[DEFAULT_STOCK_FEET.len() - 1]),
    };
    longest - end_trim
}

/// What a sheet piece is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetUse {
    #[default]
    Subfloor,
    WallSheathing,
    RoofSheathing,
}

impl SheetUse {
    /// Plain-English name for tables, e.g. `wall sheathing`.
    pub fn name(self) -> &'static str {
        match self {
            SheetUse::Subfloor => "subfloor",
            SheetUse::WallSheathing => "wall sheathing",
            SheetUse::RoofSheathing => "roof sheathing",
        }
    }
}

/// A piece of sheet goods (subfloor or sheathing) laid out in a frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetPiece {
    pub label: String,
    #[serde(default, rename = "use")]
    pub used_for: SheetUse,
    pub thickness: Length,
    /// Along the sheet's long side.
    pub length: Length,
    /// Along the sheet's short side.
    pub width: Length,
}

/// One piece of lumber in the generated frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// Stable label used on elevations and the cut list, e.g. `W1-S07`.
    pub label: String,
    pub kind: MemberKind,
    pub size: Nominal,
    pub length: Length,
    #[serde(default)]
    pub cuts: Vec<Cut>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_sizes() {
        let two_by_four: Nominal = "2x4".parse().unwrap();
        assert_eq!(two_by_four.actual_thickness().to_string(), "1-1/2\"");
        assert_eq!(two_by_four.actual_width().to_string(), "3-1/2\"");
        assert_eq!(Nominal::new(2, 8).actual_width().to_string(), "7-1/4\"");
        assert_eq!(Nominal::new(1, 4).actual_thickness().to_string(), "3/4\"");
        let deck: Nominal = "5/4x6".parse().unwrap();
        assert_eq!(deck.to_string(), "5/4x6");
        assert_eq!(deck.actual_thickness(), Length::inches(1));
        assert!(deck < Nominal::new(2, 4));
    }

    #[test]
    fn rejects_bad_sizes() {
        for bad in ["2by4", "x4", "0x4", "2x"] {
            assert!(bad.parse::<Nominal>().is_err(), "{bad}");
        }
    }
}
