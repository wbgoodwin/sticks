//! Panels: flat parts cut from sheet goods (plywood, MDF, melamine) for
//! cabinets and furniture, and the sheet materials they come from.
//!
//! Framing pieces cut from sheets (subfloor, sheathing) stay
//! [`SheetPiece`](crate::SheetPiece)s. A panel carries what a cabinet part
//! needs on top: which material it comes from, which way its grain must
//! run, how many are cut, and which edges get edge banding.

use serde::{Deserialize, Serialize};

use crate::units::Length;

/// Which way a sheet's face grain runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetGrain {
    /// Along the sheet's long side, as on almost all veneer plywood.
    #[default]
    Length,
    /// Across the sheet, along its short side.
    Width,
    /// No grain to follow (MDF, particleboard, solid-color melamine), so
    /// parts may be turned either way.
    None,
}

/// A sheet good that panels are cut from, listed in a project as
/// `[[material]]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// What panels call it, e.g. `birch-3/4`.
    pub key: String,
    /// A longer name for the shopping list, e.g. `3/4" birch plywood`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// True thickness: 3/4" plywood is usually 23/32".
    pub thickness: Length,
    /// Long side of a sheet. Default 8'.
    #[serde(default = "default_sheet_length")]
    pub length: Length,
    /// Short side of a sheet. Default 4'.
    #[serde(default = "default_sheet_width")]
    pub width: Length,
    /// Which way the face grain runs. Default along the length.
    #[serde(default, skip_serializing_if = "is_default")]
    pub grain: SheetGrain,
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

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl Material {
    /// A 4x8 sheet with its grain along the length and no price.
    pub fn sheet(key: &str, thickness: Length) -> Self {
        Material {
            key: key.to_string(),
            name: None,
            thickness,
            length: default_sheet_length(),
            width: default_sheet_width(),
            grain: SheetGrain::Length,
            price_cents: None,
        }
    }

    /// The name for tables: its own name, or its key.
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.key)
    }
}

/// Which way a panel's grain must run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelGrain {
    /// Along the panel's length, as on a cabinet side or a door.
    #[default]
    Length,
    /// Along the panel's width, as on a drawer front cut from a long strip.
    Width,
    /// Either way: a hidden part such as a back or a drawer bottom, which
    /// the optimizer may turn to save sheets.
    Any,
}

/// What a panel is in the piece it belongs to. Drives labels and grouping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelRole {
    #[default]
    Part,
    Side,
    Bottom,
    Top,
    Stretcher,
    Back,
    Shelf,
    Divider,
    Door,
    DrawerFront,
    DrawerSide,
    DrawerBack,
    DrawerBottom,
    EndPanel,
    Filler,
    ToeKick,
}

impl PanelRole {
    /// Plain-English name for tables, e.g. `drawer front`.
    pub fn name(self) -> &'static str {
        match self {
            PanelRole::Part => "part",
            PanelRole::Side => "side",
            PanelRole::Bottom => "bottom",
            PanelRole::Top => "top",
            PanelRole::Stretcher => "stretcher",
            PanelRole::Back => "back",
            PanelRole::Shelf => "shelf",
            PanelRole::Divider => "divider",
            PanelRole::Door => "door",
            PanelRole::DrawerFront => "drawer front",
            PanelRole::DrawerSide => "drawer side",
            PanelRole::DrawerBack => "drawer back",
            PanelRole::DrawerBottom => "drawer bottom",
            PanelRole::EndPanel => "end panel",
            PanelRole::Filler => "filler",
            PanelRole::ToeKick => "toe kick",
        }
    }
}

/// A flat part cut from sheet goods, listed in a project as `[[panel]]`
/// until cabinet rules generate them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// Label on the part and the cut list, e.g. `B1-side`.
    pub label: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub role: PanelRole,
    /// The [`Material`] key it is cut from.
    pub material: String,
    /// Finished length: the side the grain runs along under
    /// [`PanelGrain::Length`].
    pub length: Length,
    /// Finished width.
    pub width: Length,
    /// How many to cut. Default 1.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub quantity: u32,
    /// Which way the grain must run. Default along the length.
    #[serde(default, skip_serializing_if = "is_default")]
    pub grain: PanelGrain,
    /// Edges along the length that get edge banding, 0 to 2.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub band_length_edges: u8,
    /// Edges along the width that get edge banding, 0 to 2.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub band_width_edges: u8,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl Panel {
    /// One panel of `material`, grain along its length, no banding.
    pub fn new(label: &str, material: &str, length: Length, width: Length) -> Self {
        Panel {
            label: label.to_string(),
            role: PanelRole::Part,
            material: material.to_string(),
            length,
            width,
            quantity: 1,
            grain: PanelGrain::Length,
            band_length_edges: 0,
            band_width_edges: 0,
        }
    }

    /// Edge banding one of these panels takes, before any waste allowance.
    pub fn banding(&self) -> Length {
        self.length * self.band_length_edges as i64 + self.width * self.band_width_edges as i64
    }

    /// What is wrong with the panel as written, if anything.
    pub fn problem(&self) -> Option<String> {
        if self.length <= Length::ZERO || self.width <= Length::ZERO {
            return Some(format!(
                "panel {} needs a length and width above zero",
                self.label
            ));
        }
        if self.quantity == 0 {
            return Some(format!("panel {} has a quantity of 0", self.label));
        }
        if self.band_length_edges > 2 || self.band_width_edges > 2 {
            return Some(format!(
                "panel {} can band at most 2 edges each way",
                self.label
            ));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_read_and_write_toml() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct Doc {
            material: Vec<Material>,
            panel: Vec<Panel>,
        }
        let text = r#"
[[material]]
key = "birch-3/4"
name = "3/4\" birch plywood"
thickness = "23/32\""
price_cents = 8500

[[material]]
key = "mdf-1/4"
thickness = "1/4\""
grain = "none"

[[panel]]
label = "B1-side"
role = "side"
material = "birch-3/4"
length = "34-1/2\""
width = "23-1/4\""
quantity = 2
band_length_edges = 1

[[panel]]
label = "B1-back"
role = "back"
material = "mdf-1/4"
length = "30\""
width = "24\""
grain = "any"
"#;
        let doc: Doc = toml::from_str(text).unwrap();
        let ply = &doc.material[0];
        assert_eq!(ply.thickness, "23/32".parse().unwrap());
        assert_eq!(ply.length, Length::feet(8));
        assert_eq!(ply.grain, SheetGrain::Length);
        assert_eq!(ply.display_name(), "3/4\" birch plywood");
        assert_eq!(doc.material[1].grain, SheetGrain::None);
        let side = &doc.panel[0];
        assert_eq!(side.quantity, 2);
        assert_eq!(side.role.name(), "side");
        assert_eq!(side.banding(), "34-1/2".parse().unwrap());
        assert_eq!(doc.panel[1].quantity, 1);
        assert_eq!(doc.panel[1].grain, PanelGrain::Any);

        let back = toml::to_string_pretty(&doc).unwrap();
        assert!(!back.contains("quantity = 1"), "{back}");
        assert!(back.contains("thickness = '23/32\""), "{back}");
        assert_eq!(toml::from_str::<Doc>(&back).unwrap(), doc);
    }

    #[test]
    fn problems_name_the_panel() {
        let mut p = Panel::new("X1", "ply", Length::inches(10), Length::ZERO);
        assert!(p.problem().unwrap().contains("X1"));
        p.width = Length::inches(5);
        assert_eq!(p.problem(), None);
        p.band_width_edges = 3;
        assert!(p.problem().is_some());
        p.band_width_edges = 0;
        p.quantity = 0;
        assert!(p.problem().is_some());
    }
}
