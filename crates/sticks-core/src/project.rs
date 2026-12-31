//! The project file: a plain-text TOML description of a structure that diffs
//! cleanly in Git.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::joint::JointKind;
use crate::lumber::Nominal;
use crate::panel::{Material, Panel};
use crate::units::Length;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
    /// Stages of the build the builder already has the lumber for, such as
    /// `floor` or `wall front`, kept off the shopping list. See the rules
    /// crate's `Section` for the names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_hand: Vec<String>,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default, rename = "stock", skip_serializing_if = "Vec::is_empty")]
    pub stock: Vec<Stock>,
    /// Sheet goods on offer (subfloor and sheathing).
    #[serde(default, rename = "sheet", skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<SheetStock>,
    /// The footprint of a rectangular building. When present, its four outside
    /// walls (`front`, `back`, `left`, `right`) are generated from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building: Option<Building>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<Floor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof: Option<Roof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub porch: Option<Porch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheathing: Option<Sheathing>,
    /// A deck standing on its own footings, apart from any building.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<Deck>,
    /// Connectors and their nails. Left out, the shopping list carries the
    /// connectors every design needs, nailed, with no prices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware: Option<Hardware>,
    #[serde(default, rename = "wall", skip_serializing_if = "Vec::is_empty")]
    pub walls: Vec<Wall>,
    /// Sheet goods that panels are cut from (cabinets and furniture).
    #[serde(default, rename = "material", skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<Material>,
    /// Flat parts cut from those sheets, planned by the sheet optimizer.
    #[serde(default, rename = "panel", skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
}

/// A rectangular footprint. The front wall runs along `width`; the side walls
/// run along `depth`, front to back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    /// Outside to outside, along the front wall.
    pub width: Length,
    /// Outside to outside, front to back.
    pub depth: Length,
    /// The front wall, subfloor to top of cap plate. With a lean-to roof this
    /// is the high wall, and the back and side walls follow the pitch. Under
    /// a gable roof every wall is this tall and the gables sit on the sides.
    pub height: Length,
}

/// A floor platform on beams, covering the building's footprint. Joists run
/// front to back; beams and rim joists run along the front.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Floor {
    /// Joist and rim size. Default 2x6.
    pub joist: Nominal,
    /// Joist spacing, on center. Defaults to the rules' spacing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_center: Option<Length>,
    /// Beam size. Default 4x6.
    pub beam: Nominal,
    /// Boards laminated into each beam, such as 2 for a doubled 2x8. Default 1.
    pub beam_plies: u8,
    /// Beam lines, front to back, the outer two under the rims. Default 2.
    pub beams: u8,
    /// What the beams sit on. Default piers.
    pub support: FloorSupport,
    /// Post size, when the beams sit on posts. Default 4x4.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post: Option<Nominal>,
    /// Post length, pier top to beam bottom, when the beams sit on posts.
    /// Default 12".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_height: Option<Length>,
    /// Most room between piers along a beam. Default 6'.
    pub pier_spacing: Length,
    /// From each end of a beam to the center of its end pier. Default 12".
    pub pier_inset: Length,
    /// Subfloor sheet thickness. Default 3/4".
    pub subfloor: Length,
}

impl Default for Floor {
    fn default() -> Self {
        Floor {
            joist: Nominal::new(2, 6),
            on_center: None,
            beam: Nominal::new(4, 6),
            beam_plies: 1,
            beams: 2,
            support: FloorSupport::Piers,
            post: None,
            post_height: None,
            pier_spacing: Length::feet(6),
            pier_inset: Length::inches(12),
            subfloor: Length::from_sixteenths(12),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FloorSupport {
    /// Beams on piers; beam joints land on a pier.
    #[default]
    Piers,
    /// Beams laid on grade as skids; no piers.
    Skids,
    /// Beams on short posts, each post on a pier; beam joints land on a post.
    Posts,
}

impl Floor {
    /// The post under each beam, when the beams sit on posts.
    pub fn post_size(&self) -> Nominal {
        self.post.unwrap_or(Nominal::new(4, 4))
    }

    /// Pier top to beam bottom, when the beams sit on posts.
    pub fn post_length(&self) -> Length {
        self.post_height.unwrap_or(Length::inches(12))
    }
}

/// The metal connectors at the joints and the nails or screws that hold
/// them. Every connector the design needs is on the list unless `parts`
/// says `none` for its joint; the extra ties are off unless asked for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hardware {
    /// Nails or connector screws. Default nails.
    pub fasten_with: Fastening,
    /// Every extra tie for a high-wind area: rafters at the ridge, joists on
    /// beams, studs to plates and the deck's lateral ties.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub high_wind: bool,
    /// Extra ties to add without `high_wind`, by joint, such as
    /// `joist_on_beam`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add: Vec<JointKind>,
    /// A model to use in place of the catalog's pick for a kind of joint, or
    /// `none` to leave that joint's connector off, such as
    /// `rafter_on_plate = "H1"`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<JointKind, String>,
    /// Price in cents by model for connectors, and per box for fasteners,
    /// such as `"H2.5A" = 89`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub prices_cents: BTreeMap<String, u32>,
}

impl Hardware {
    /// Whether joints of `kind` get a connector.
    pub fn wants(&self, kind: JointKind) -> bool {
        if self.parts.get(&kind).is_some_and(|p| p == "none") {
            return false;
        }
        kind.required() || self.high_wind || self.add.contains(&kind)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fastening {
    /// The nails each connector's catalog listing calls for.
    #[default]
    Nails,
    /// Connector screws, one in each nail hole.
    Screws,
}

/// The roof over a building.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roof {
    #[serde(default)]
    pub kind: RoofKind,
    /// Rise per foot of run, written like `3:12`.
    pub pitch: Pitch,
    /// Rafter size. Default 2x6.
    #[serde(default = "default_rafter")]
    pub rafter: Nominal,
    /// Rafter spacing, on center. Defaults to the rules' spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_center: Option<Length>,
    /// Level distance the rafters run past the front wall. Default 12".
    #[serde(default = "default_overhang")]
    pub front_overhang: Length,
    /// Level distance the rafters run past the back wall. Default 12".
    #[serde(default = "default_overhang")]
    pub back_overhang: Length,
    /// Fascia size, nailed to the rafter tails. Defaults to two sizes up
    /// from the rafter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fascia: Option<Nominal>,
    /// Gable roofs: the ridge board. Defaults to two sizes up from the rafter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge: Option<Nominal>,
    /// Gable roofs: collar ties across rafter pairs, in the upper third.
    /// Default 2x4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collar_tie: Option<Nominal>,
    /// Species of the rafters (No. 2 grade), for the span tables. Also
    /// covers the porch rafters. Default southern pine.
    #[serde(default, skip_serializing_if = "is_default")]
    pub species: FramingSpecies,
    /// Ground snow load where the building stands, pounds per square foot.
    /// Ask the building department; Fairfax County, Virginia uses 25.
    /// Default 30, the lightest snow the code's rafter tables carry.
    #[serde(
        default = "default_ground_snow",
        skip_serializing_if = "is_default_ground_snow"
    )]
    pub ground_snow_psf: u32,
    /// Weight of the roof itself, pounds per square foot: 10 for asphalt
    /// shingles or metal, 20 for heavier roofing. Default 10.
    #[serde(
        default = "default_roof_dead",
        skip_serializing_if = "is_default_roof_dead"
    )]
    pub dead_psf: u32,
    /// Whether a ceiling is fastened to the underside of the rafters, which
    /// holds them to a stiffer deflection limit. Default no.
    #[serde(default, skip_serializing_if = "is_default")]
    pub ceiling: bool,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Ground snow a roof is checked for when the project doesn't say.
pub const DEFAULT_GROUND_SNOW_PSF: u32 = 30;
/// Roof dead load when the project doesn't say.
pub const DEFAULT_ROOF_DEAD_PSF: u32 = 10;

fn default_ground_snow() -> u32 {
    DEFAULT_GROUND_SNOW_PSF
}

fn is_default_ground_snow(v: &u32) -> bool {
    *v == DEFAULT_GROUND_SNOW_PSF
}

fn default_roof_dead() -> u32 {
    DEFAULT_ROOF_DEAD_PSF
}

fn is_default_roof_dead(v: &u32) -> bool {
    *v == DEFAULT_ROOF_DEAD_PSF
}

/// Species of framing lumber in the code's joist and rafter span tables
/// (IRC R802.4.1), all No. 2 grade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FramingSpecies {
    /// Southern yellow pine, the usual pressure-treated and framing lumber
    /// in the Southeast and Mid-Atlantic.
    #[default]
    SouthernPine,
    /// Spruce-pine-fir, the usual kiln-dried "SPF" stud and framing stock.
    SprucePineFir,
    DouglasFirLarch,
    HemFir,
}

impl FramingSpecies {
    pub fn name(self) -> &'static str {
        match self {
            FramingSpecies::SouthernPine => "southern pine",
            FramingSpecies::SprucePineFir => "spruce-pine-fir",
            FramingSpecies::DouglasFirLarch => "Douglas fir-larch",
            FramingSpecies::HemFir => "hem-fir",
        }
    }
}

impl Default for Roof {
    /// A lean-to at 4:12 with every other choice at its default.
    fn default() -> Self {
        Roof {
            kind: RoofKind::default(),
            pitch: Pitch::new(Length::inches(4)),
            rafter: default_rafter(),
            on_center: None,
            front_overhang: default_overhang(),
            back_overhang: default_overhang(),
            fascia: None,
            ridge: None,
            collar_tie: None,
            species: FramingSpecies::default(),
            ground_snow_psf: DEFAULT_GROUND_SNOW_PSF,
            dead_psf: DEFAULT_ROOF_DEAD_PSF,
            ceiling: false,
        }
    }
}

fn default_rafter() -> Nominal {
    Nominal::new(2, 6)
}

fn default_overhang() -> Length {
    Length::inches(12)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoofKind {
    /// A single slope, high at the front wall and low at the back.
    #[default]
    LeanTo,
    /// Two slopes meeting at a ridge that runs along the front, with the
    /// gables over the side walls.
    Gable,
}

/// A covered porch across the front of the building: posts on piers, a beam
/// on the posts, and a roof hung from a ledger on the front wall that slopes
/// down to the beam.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Porch {
    /// From the front wall's outside face to the outside of the posts.
    /// Default 6'.
    pub depth: Length,
    /// Post size. Default 4x4.
    pub post: Nominal,
    /// Most room between posts, center to center. Default 8'.
    pub post_spacing: Length,
    /// Beam size. Default 2x8.
    pub beam: Nominal,
    /// Boards laminated into the beam. Default 2.
    pub beam_plies: u8,
    /// Rafter size. Defaults to the roof's rafters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rafter: Option<Nominal>,
    /// Defaults to the roof's pitch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch: Option<Pitch>,
    /// Level distance the rafters run past the beam. Default 12".
    pub overhang: Length,
    /// Ledger size. Defaults to two sizes up from the rafter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger: Option<Nominal>,
    /// Top of the ledger above the subfloor. Defaults to just under the front
    /// wall's top plates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger_height: Option<Length>,
    /// A deck under the porch roof. Leave it out for open ground.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck: Option<PorchDeck>,
}

/// A porch deck a step below the subfloor: joists hung from a ledger on the
/// floor's front rim, out to a rim over a beam on piers under the porch
/// posts, with decking boards across the joists. The posts stand on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PorchDeck {
    /// Joist, rim and ledger size. Defaults to the floor's joists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joist: Option<Nominal>,
    /// Beam size, under the outer rim. Default 4x6.
    pub beam: Nominal,
    /// Decking boards, laid along the front. Default 5/4x6.
    pub decking: Nominal,
    /// Space between decking boards. Default 1/8".
    pub gap: Length,
    /// How far the top of the decking sits below the subfloor. Default 1".
    pub step_down: Length,
}

impl Default for PorchDeck {
    fn default() -> Self {
        PorchDeck {
            joist: None,
            beam: Nominal::new(4, 6),
            decking: "5/4x6".parse().expect("5/4x6 is a lumber size"),
            gap: Length::from_sixteenths(2),
            step_down: Length::inches(1),
        }
    }
}

impl Default for Porch {
    fn default() -> Self {
        Porch {
            depth: Length::feet(6),
            post: Nominal::new(4, 4),
            post_spacing: Length::feet(8),
            beam: Nominal::new(2, 8),
            beam_plies: 2,
            rafter: None,
            pitch: None,
            overhang: Length::inches(12),
            ledger: None,
            ledger_height: None,
            deck: None,
        }
    }
}

/// A deck standing on its own footings: joists on center across beams,
/// the beams on posts or straight on piers, and decking boards across the
/// joists. Its sizes are checked against the prescriptive deck tables of
/// the International Residential Code (section R507).
///
/// In plan the beams run along `width` and the joists along `depth`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Deck {
    /// Along the beams, outside to outside. Default 12'.
    pub width: Length,
    /// Along the joists, outside to outside. Default 12'.
    pub depth: Length,
    /// Ground to the top of the decking. Default 18".
    pub height: Length,
    /// Joist and rim size. Default 2x8.
    pub joist: Nominal,
    /// Joist spacing, on center. Defaults to the rules' spacing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_center: Option<Length>,
    /// Beam board size. Default 2x8.
    pub beam: Nominal,
    /// Boards laminated into each beam. Default 2.
    pub beam_plies: u8,
    /// Beam lines across the joists, the outer two near the ends. Default 2.
    pub beams: u8,
    /// Whether the joists sit on the beams or hang between them. Default
    /// under.
    pub beam_style: BeamStyle,
    /// With beams under the joists: how far the joists run past the outer
    /// beams' outside faces. Default 0".
    pub overhang: Length,
    /// What the beams sit on. Default piers.
    pub support: DeckSupport,
    /// Post size, when the beams sit on posts. Default 4x4.
    pub post: Nominal,
    /// Most room between supports along a beam, center to center. Defaults
    /// to the longest span the code's beam table allows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_spacing: Option<Length>,
    /// From each end of a beam to the center of its end support. Default 12".
    pub post_inset: Length,
    /// Decking boards, laid across the joists. Default 5/4x6.
    pub decking: Nominal,
    /// What the decking is, which sets how far apart the joists may be.
    /// Default wood.
    pub decking_material: DeckingMaterial,
    /// Space between decking boards. Default 1/8".
    pub gap: Length,
    /// Which deck rules the sizes are checked against. Default the plain
    /// 2021 IRC.
    pub code: DeckCode,
    /// Wood species group for the span tables. Default southern pine.
    pub species: Species,
    /// Soil bearing pressure for footing sizes, pounds per square foot.
    /// Default 1500, the code's floor when the soil isn't tested.
    pub soil_psf: u32,
    /// Live load the deck is designed for, pounds per square foot.
    /// Default 40. Heavier snow loads need tables Sticks doesn't carry.
    pub live_psf: u32,
    /// Local frost depth, which the footings go below. Ask the building
    /// department; left out, only the code's 12" minimum is shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frost_depth: Option<Length>,
    /// Pier tops above the ground. Default 2".
    pub pier_above_grade: Length,
    /// Whether the deck stands on its own or hangs from the house on a
    /// ledger along its back edge. Default freestanding.
    pub attach: DeckAttach,
    /// What holds a ledger to the house's band joist. Default 1/2" lag
    /// screws.
    pub ledger_fasteners: LedgerFasteners,
    /// When the open sides get guards. Default where the code needs them.
    pub guards: GuardRule,
    /// Stairs down to the ground.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<DeckStairs>,
    /// Where the deck sits on the lot, for the site plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<DeckSite>,
}

impl Default for Deck {
    fn default() -> Self {
        Deck {
            width: Length::feet(12),
            depth: Length::feet(12),
            height: Length::inches(18),
            joist: Nominal::new(2, 8),
            on_center: None,
            beam: Nominal::new(2, 8),
            beam_plies: 2,
            beams: 2,
            beam_style: BeamStyle::Under,
            overhang: Length::ZERO,
            support: DeckSupport::Piers,
            post: Nominal::new(4, 4),
            post_spacing: None,
            post_inset: Length::inches(12),
            decking: "5/4x6".parse().expect("5/4x6 is a lumber size"),
            decking_material: DeckingMaterial::Wood,
            gap: Length::from_sixteenths(2),
            code: DeckCode::Irc2021,
            species: Species::SouthernPine,
            soil_psf: 1500,
            live_psf: 40,
            frost_depth: None,
            pier_above_grade: Length::inches(2),
            attach: DeckAttach::Freestanding,
            ledger_fasteners: LedgerFasteners::LagScrews,
            guards: GuardRule::Auto,
            stairs: Vec::new(),
            site: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeckAttach {
    /// On its own footings all round, beams at the front and back.
    #[default]
    Freestanding,
    /// The back edge is a ledger bolted to the house's band joist, and the
    /// joists hang from it.
    Ledger,
}

/// Fasteners through a deck ledger into the house, as the IRC's ledger
/// table lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LedgerFasteners {
    /// 1/2" lag screws.
    #[default]
    LagScrews,
    /// 1/2" through-bolts with nuts and washers.
    Bolts,
    /// 1/2" through-bolts with a 1/2" stack of washers between the ledger
    /// and the house, to let water drain.
    BoltsWithSpacers,
}

impl LedgerFasteners {
    pub fn name(self) -> &'static str {
        match self {
            LedgerFasteners::LagScrews => "1/2\" lag screws",
            LedgerFasteners::Bolts => "1/2\" through-bolts",
            LedgerFasteners::BoltsWithSpacers => "1/2\" through-bolts with 1/2\" washer spacers",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GuardRule {
    /// Guards on every open side when the decking is more than 30" above
    /// the ground, as the code requires.
    #[default]
    Auto,
    /// Guards on every open side, however low.
    Always,
    /// No guards. Fails the code check when they're needed.
    Never,
}

/// A side of a deck, seen from above with the front at the bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeckSide {
    #[default]
    Front,
    Back,
    Left,
    Right,
}

impl DeckSide {
    pub fn name(self) -> &'static str {
        match self {
            DeckSide::Front => "front",
            DeckSide::Back => "back",
            DeckSide::Left => "left",
            DeckSide::Right => "right",
        }
    }
}

/// A flight of stairs from the decking down to a concrete pad at grade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DeckStairs {
    /// The side it leaves from. Default front.
    pub side: DeckSide,
    /// From the start of that side to the stair's near edge: from the left
    /// end along the front or back, from the front along the left or right.
    /// Default 0".
    pub at: Length,
    /// Outside to outside of the stringers. Default 36", the code's least.
    pub width: Length,
    /// Tread boards, two to a tread. Default 2x6.
    pub tread: Nominal,
    /// Cut stringer size. Default 2x12.
    pub stringer: Nominal,
}

impl Default for DeckStairs {
    fn default() -> Self {
        DeckStairs {
            side: DeckSide::Front,
            at: Length::ZERO,
            width: Length::inches(36),
            tread: Nominal::new(2, 6),
            stringer: Nominal::new(2, 12),
        }
    }
}

/// The lot around a deck, for the site plan. Seen from above with the
/// street at the bottom; the deck's front faces the back of the lot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DeckSite {
    /// Along the street. Default 80'.
    pub lot_width: Length,
    /// From the street to the rear lot line. Default 120'.
    pub lot_depth: Length,
    /// From the left lot line to the deck's left side. Default 20'.
    pub from_left: Length,
    /// From the rear lot line to the deck's front edge. Default 40'.
    pub from_rear: Length,
    /// The house, drawn for reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub house: Option<SiteHouse>,
    /// Least distance the zoning allows from the deck to any lot line.
    /// Left out, distances are shown but not checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setback: Option<Length>,
    /// The street's name, written along the bottom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    /// The address, in the sheet's title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

impl Default for DeckSite {
    fn default() -> Self {
        DeckSite {
            lot_width: Length::feet(80),
            lot_depth: Length::feet(120),
            from_left: Length::feet(20),
            from_rear: Length::feet(40),
            house: None,
            setback: None,
            street: None,
            address: None,
        }
    }
}

/// The house on a site plan, as a rectangle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SiteHouse {
    /// From the left lot line to the house's left side.
    pub from_left: Length,
    /// From the street to the house's front.
    pub from_street: Length,
    pub width: Length,
    pub depth: Length,
}

impl Default for SiteHouse {
    fn default() -> Self {
        SiteHouse {
            from_left: Length::feet(15),
            from_street: Length::feet(30),
            width: Length::feet(40),
            depth: Length::feet(30),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BeamStyle {
    /// Joists sit on top of the beams and may run past them.
    #[default]
    Under,
    /// Joists hang in hangers between beams level with them, for a deck too
    /// low for beams underneath.
    Flush,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeckSupport {
    /// Beams straight on concrete piers.
    #[default]
    Piers,
    /// Beams on posts, each post on a concrete pier.
    Posts,
    /// Beams on precast concrete deck blocks set on the ground.
    Blocks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeckingMaterial {
    /// Wood boards: 5/4 boards span 16", 2x boards 24".
    #[default]
    Wood,
    /// Plastic or wood-plastic composite boards, which span what their
    /// maker's listing says.
    Composite,
}

/// A set of deck rules to check a deck against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeckCode {
    /// The International Residential Code's prescriptive deck tables
    /// (R507), with no local changes.
    #[default]
    Irc2021,
    /// Fairfax County, Virginia's Typical Deck Details (2021 Virginia
    /// Residential Code), which permit drawings there may follow.
    Fairfax2021,
}

impl DeckCode {
    pub fn name(self) -> &'static str {
        match self {
            DeckCode::Irc2021 => "2021 IRC, section R507",
            DeckCode::Fairfax2021 => "Fairfax County Typical Deck Details (2021 VRC)",
        }
    }
}

/// Wood species groups in the code's deck span tables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Species {
    #[default]
    SouthernPine,
    /// Douglas fir-larch, hem-fir and spruce-pine-fir, incised for treatment.
    DouglasFir,
    /// Redwood, western cedars, ponderosa pine and red pine.
    Redwood,
}

impl Species {
    pub fn name(self) -> &'static str {
        match self {
            Species::SouthernPine => "southern pine",
            Species::DouglasFir => "Douglas fir-larch, hem-fir or SPF",
            Species::Redwood => "redwood, western cedar, ponderosa or red pine",
        }
    }
}

/// Sheathing on the outside walls and the roof. Leave a thickness out to skip
/// that part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Sheathing {
    /// Wall sheathing thickness, such as 7/16".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall: Option<Length>,
    /// Roof sheathing thickness, such as 1/2". Also covers the porch roof.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof: Option<Length>,
}

/// A roof pitch: inches of rise per 12" of level run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Pitch {
    pub rise: Length,
}

impl Pitch {
    /// The run every pitch is written against.
    pub const RUN: Length = Length::inches(12);

    pub fn new(rise: Length) -> Self {
        Pitch { rise }
    }

    /// How far the roof rises over `run`, to the nearest sixteenth.
    pub fn rise_over(self, run: Length) -> Length {
        run.mul_div(self.rise.sixteenths(), Self::RUN.sixteenths())
    }

    /// Length along the slope for a level `run`, to the nearest sixteenth.
    pub fn slope_length(self, run: Length) -> Length {
        Length::from_inches_f64(run.as_inches_f64() * self.secant())
    }

    /// Length along the slope per unit of level run.
    pub fn secant(self) -> f64 {
        let r = self.rise.as_inches_f64() / 12.0;
        (1.0 + r * r).sqrt()
    }
}

impl fmt::Display for Pitch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rise = format!("{:#}", self.rise);
        write!(f, "{}:12", rise.trim_end_matches('"'))
    }
}

impl FromStr for Pitch {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || format!("{s:?} is not a pitch; write rise per foot like 3:12");
        let (rise, run) = s.split_once(':').ok_or_else(bad)?;
        if run.trim() != "12" {
            return Err(bad());
        }
        let rise: Length = rise.trim().parse().map_err(|_| bad())?;
        if rise <= Length::ZERO || rise >= Length::inches(24) {
            return Err(format!(
                "{s:?} is outside what Sticks can frame; pick a rise between 0 and 24"
            ));
        }
        Ok(Pitch { rise })
    }
}

impl TryFrom<String> for Pitch {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Pitch> for String {
    fn from(p: Pitch) -> String {
        p.to_string()
    }
}

impl JsonSchema for Pitch {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Pitch".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "Roof pitch as inches of rise per 12\" of run, written like \"4:12\" or \"3-1/2:12\". The rise is more than 0 and less than 24.",
            "examples": ["2:12", "4:12", "6:12"]
        })
    }
}

/// Sheet goods on offer in one thickness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetStock {
    pub thickness: Length,
    /// Long side. Default 8'.
    #[serde(default = "default_sheet_length")]
    pub length: Length,
    /// Short side. Default 4'.
    #[serde(default = "default_sheet_width")]
    pub width: Length,
    /// Price per sheet in cents. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cents: Option<u32>,
}

fn default_sheet_length() -> Length {
    Length::feet(8)
}

fn default_sheet_width() -> Length {
    Length::feet(4)
}

impl SheetStock {
    /// A plain 4x8 sheet with no price, for thicknesses the project lists no
    /// stock for.
    pub fn standard(thickness: Length) -> Self {
        SheetStock {
            thickness,
            length: default_sheet_length(),
            width: default_sheet_width(),
            price_cents: None,
        }
    }
}

/// Framing conventions. Every default is documented here so builders can see
/// what the tool assumes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    /// Stud and joist spacing, on center. Default 16".
    pub on_center: Length,
    /// Saw blade width lost on every cut. Default 1/8".
    pub kerf: Length,
    /// Trimmed off each stock board to square factory ends. Default 0".
    pub end_trim: Length,
    /// Lumber size for wall studs and plates. Default 2x4.
    pub wall_lumber: Nominal,
    /// Which end of each wall stud layout is measured from. Default left.
    pub layout_from: LayoutStart,
    /// How a wall end marked `corner` is backed. Default three-stud.
    pub corner_style: CornerStyle,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            on_center: Length::inches(16),
            kerf: Length::from_sixteenths(2),
            end_trim: Length::ZERO,
            wall_lumber: Nominal::new(2, 4),
            layout_from: LayoutStart::Left,
            corner_style: CornerStyle::ThreeStud,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LayoutStart {
    #[default]
    Left,
    Right,
}

/// Corner backing on the wall that runs through a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CornerStyle {
    /// End stud, 1-1/2" spacer blocks, then a backer stud. The butting wall's
    /// end stud makes the third.
    #[default]
    ThreeStud,
}

/// What happens at one end of a wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallEnd {
    /// A single end stud: a free end, or a wall that butts into another.
    #[default]
    Plain,
    /// This wall runs through a corner and backs the wall that butts into it.
    Corner,
}

/// Stock boards available at the lumber yard for one nominal size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stock {
    pub size: Nominal,
    pub lengths: Vec<Length>,
    /// Price per board in cents, parallel to `lengths`. Optional.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prices_cents: Vec<u32>,
}

/// A straight stud wall, seen from outside.
///
/// A wall whose id names a side of the building (`front`, `back`, `left`,
/// `right`) takes its length, height and ends from the building and leaves
/// those fields out. Any other wall gives them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Length>,
    /// Overall height, bottom of bottom plate to top of top plates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_end: Option<WallEnd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_end: Option<WallEnd>,
    /// Centers of partitions that tee into this wall, from its left end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tees: Vec<Length>,
    #[serde(default, rename = "opening", skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<Opening>,
}

/// A door, window or rough opening, positioned from the wall's left end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub kind: OpeningKind,
    /// Distance from the wall's left end to the left side of the rough opening.
    pub offset: Length,
    pub width: Length,
    pub height: Length,
    /// Bottom of the rough opening above the floor. Doors use 0.
    #[serde(default)]
    pub sill_height: Length,
    /// Header size, chosen by the user (the tool does not size headers).
    pub header: Nominal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    Door,
    Window,
    /// A small penetration, such as a mini-split line set.
    Penetration,
}

/// The usual rough opening for a kind of opening, used when a request
/// doesn't give a size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsualOpening {
    pub width: Length,
    pub height: Length,
    pub sill_height: Length,
    pub header: Nominal,
}

impl OpeningKind {
    /// A 36" door's rough opening (38-1/2" x 82-1/2"), a 36" x 36" window
    /// at a 44" sill, or a 4" square penetration a foot up.
    pub fn usual(self) -> UsualOpening {
        let (width, height, sill_height, header) = match self {
            OpeningKind::Door => (
                Length::from_sixteenths(616),
                Length::from_sixteenths(1320),
                Length::ZERO,
                Nominal::new(2, 8),
            ),
            OpeningKind::Window => (
                Length::inches(36),
                Length::inches(36),
                Length::inches(44),
                Nominal::new(2, 6),
            ),
            OpeningKind::Penetration => (
                Length::inches(4),
                Length::inches(4),
                Length::feet(1),
                Nominal::new(2, 4),
            ),
        };
        UsualOpening {
            width,
            height,
            sill_height,
            header,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error(transparent)]
    Parse(#[from] toml::de::Error),
    #[error(transparent)]
    Write(#[from] toml::ser::Error),
}

impl Project {
    pub fn from_toml(text: &str) -> Result<Self, ProjectError> {
        Ok(toml::from_str(text)?)
    }

    pub fn to_toml(&self) -> Result<String, ProjectError> {
        Ok(toml::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHED_WALL: &str = r#"
name = "Backyard shed"

[rules]
on_center = "16\""
kerf = "1/8\""

[[stock]]
size = "2x4"
lengths = ["8'", "10'", "12'", "16'"]
prices_cents = [498, 698, 849, 1149]

[[wall]]
id = "W1"
length = "18'"
height = "10'"
left_end = "corner"
tees = ["11'"]

[[wall.opening]]
kind = "door"
offset = "6' 3\""
width = "38-1/2\""
height = "82-1/2\""
header = "2x8"

[[wall.opening]]
kind = "penetration"
offset = "14'"
width = "4\""
height = "4\""
sill_height = "1'"
header = "2x4"
"#;

    #[test]
    fn loads_a_project_file() {
        let p = Project::from_toml(SHED_WALL).unwrap();
        assert_eq!(p.rules.kerf, Length::from_sixteenths(2));
        assert_eq!(p.rules.wall_lumber, Nominal::new(2, 4));
        assert_eq!(p.walls[0].openings[0].width.to_string(), "3' 2-1/2\"");
        assert_eq!(p.walls[0].openings[1].kind, OpeningKind::Penetration);
        assert_eq!(p.stock[0].lengths[3], Length::feet(16));
        assert_eq!(p.walls[0].left_end, Some(WallEnd::Corner));
        assert_eq!(p.walls[0].right_end, None);
        assert_eq!(p.walls[0].tees, vec![Length::feet(11)]);
    }

    #[test]
    fn round_trips() {
        let p = Project::from_toml(SHED_WALL).unwrap();
        let text = p.to_toml().unwrap();
        assert_eq!(Project::from_toml(&text).unwrap(), p);
    }

    #[test]
    fn loads_a_building_with_floor_and_roof() {
        let p = Project::from_toml(
            r#"
name = "Shed"
[building]
width = "18'"
depth = "14'"
height = "10'"
[floor]
beams = 3
[roof]
pitch = "3-1/2:12"
[[sheet]]
thickness = "3/4\""
price_cents = 4599
[[wall]]
id = "front"
"#,
        )
        .unwrap();
        let roof = p.roof.as_ref().unwrap();
        assert_eq!(roof.pitch.rise, Length::from_sixteenths(56));
        assert_eq!(roof.pitch.to_string(), "3-1/2:12");
        assert_eq!(roof.rafter, Nominal::new(2, 6));
        assert_eq!(roof.front_overhang, Length::inches(12));
        let floor = p.floor.as_ref().unwrap();
        assert_eq!(floor.beams, 3);
        assert_eq!(floor.joist, Nominal::new(2, 6));
        assert_eq!(p.sheets[0].length, Length::feet(8));
        assert_eq!(p.walls[0].length, None);
        let text = p.to_toml().unwrap();
        assert_eq!(Project::from_toml(&text).unwrap(), p);
    }

    #[test]
    fn loads_hardware_and_posts() {
        let p = Project::from_toml(
            r#"
name = "Shed"
[building]
width = "12'"
depth = "8'"
height = "8'"
[floor]
support = "posts"
post_height = "18\""
[hardware]
fasten_with = "screws"
add = ["joist_on_beam"]
[hardware.parts]
rafter_on_plate = "H1"
stud_to_plate = "none"
[hardware.prices_cents]
"H2.5A" = 89
"#,
        )
        .unwrap();
        let floor = p.floor.as_ref().unwrap();
        assert_eq!(floor.support, FloorSupport::Posts);
        assert_eq!(floor.post_size(), Nominal::new(4, 4));
        assert_eq!(floor.post_length(), Length::inches(18));
        let hw = p.hardware.as_ref().unwrap();
        assert_eq!(hw.fasten_with, Fastening::Screws);
        assert!(hw.wants(JointKind::JoistOnBeam));
        assert!(hw.wants(JointKind::RafterOnPlate));
        assert!(!hw.wants(JointKind::StudToPlate));
        assert!(!hw.wants(JointKind::DeckLateral));
        assert_eq!(hw.parts[&JointKind::RafterOnPlate], "H1");
        assert_eq!(hw.prices_cents["H2.5A"], 89);
        let text = p.to_toml().unwrap();
        assert_eq!(Project::from_toml(&text).unwrap(), p);
    }

    #[test]
    fn pitch_rejects_other_runs() {
        assert!("3:10".parse::<Pitch>().is_err());
        assert!("0:12".parse::<Pitch>().is_err());
        assert_eq!(
            Pitch::new(Length::inches(3))
                .rise_over(Length::inches(164) + Length::from_sixteenths(8)),
            Length::from_sixteenths(41 * 16 + 2)
        );
    }

    #[test]
    fn shed_files_save_without_panel_entries() {
        for text in [
            include_str!("../../../crates/sticks-schema/tests/legacy/shed.toml"),
            include_str!("../../../crates/sticks-schema/tests/legacy/deck.toml"),
        ] {
            let p = Project::from_toml(text).unwrap();
            assert!(p.materials.is_empty() && p.panels.is_empty());
            let saved = p.to_toml().unwrap();
            assert!(!saved.contains("[[material]]") && !saved.contains("[[panel]]"));
            assert_eq!(Project::from_toml(&saved).unwrap(), p);
        }
    }

    #[test]
    fn panels_ride_along_with_a_shed() {
        let text = format!(
            "{}\n{}",
            include_str!("../../../crates/sticks-schema/tests/legacy/shed.toml"),
            r#"
[[material]]
key = "birch-3/4"
thickness = "23/32\""

[[panel]]
label = "S1"
material = "birch-3/4"
length = "24\""
width = "11-7/32\""
quantity = 4
"#
        );
        let p = Project::from_toml(&text).unwrap();
        assert_eq!(p.materials[0].thickness, Length::from_sixty_fourths(46));
        assert_eq!(p.panels[0].width.to_string(), "11-7/32\"");
        let saved = p.to_toml().unwrap();
        assert_eq!(Project::from_toml(&saved).unwrap(), p);
    }

    #[test]
    fn unknown_keys_are_errors() {
        let err = Project::from_toml("name = \"x\"\nwals = []").unwrap_err();
        assert!(err.to_string().contains("wals"));
    }
}
