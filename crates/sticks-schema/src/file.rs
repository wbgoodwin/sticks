//! The project file: a design in the schema's shape, plus the settings a
//! design doesn't hold (stock, prices, connectors, the saw), as TOML.
//!
//! ```toml
//! schema = "sticks/1"
//! name = "Backyard shed"
//!
//! [[structure]]
//! kind = "building"
//! id = "building"
//! width = "18'"
//! ```
//!
//! Files from before the schema, with `[building]` and `[[wall]]` at the
//! top, still open: [`load_project`] reads either, and [`save_project`]
//! always writes this shape.

use serde::{Deserialize, Serialize};
use sticks_core::{
    CornerStyle, Hardware, Length, Material, Panel, Project, Rules, SheetStock, Stock,
};

use crate::convert::{blank_project, compact_design, to_project_leniently};
use crate::types::{Design, FramingSpec, Structure, Version};

/// A project file in the schema's shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFile {
    /// Always "sticks/1".
    pub schema: Version,
    pub name: String,
    /// Stages of the build the builder already has the lumber for, such as
    /// `floor` or `wall front`, kept off the shopping list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_hand: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framing: Option<FramingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutting: Option<Cutting>,
    #[serde(default, rename = "structure", skip_serializing_if = "Vec::is_empty")]
    pub structures: Vec<Structure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware: Option<Hardware>,
    #[serde(default, rename = "stock", skip_serializing_if = "Vec::is_empty")]
    pub stock: Vec<Stock>,
    #[serde(default, rename = "sheet", skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<SheetStock>,
    #[serde(default, rename = "material", skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<Material>,
    #[serde(default, rename = "panel", skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
}

/// How boards are cut: the shop's settings, not the design's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cutting {
    /// Saw blade width lost on every cut. Default 1/8".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerf: Option<Length>,
    /// Trimmed off each stock board to square factory ends. Default 0".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_trim: Option<Length>,
    /// How a wall end marked `corner` is backed. Default three-stud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_style: Option<CornerStyle>,
}

impl ProjectFile {
    /// The design part, as the schema's JSON holds it.
    pub fn design(&self) -> Design {
        Design {
            schema: self.schema,
            name: self.name.clone(),
            framing: self.framing.clone(),
            structures: self.structures.clone(),
            questions: Vec::new(),
        }
    }

    /// A project with the file's settings and nothing to build yet, which
    /// the design is then laid over.
    fn base(&self) -> Project {
        let d = Rules::default();
        let cut = self.cutting.clone().unwrap_or(Cutting {
            kerf: None,
            end_trim: None,
            corner_style: None,
        });
        let mut p = blank_project(&self.name);
        p.on_hand = self.on_hand.clone();
        p.rules = Rules {
            kerf: cut.kerf.unwrap_or(d.kerf),
            end_trim: cut.end_trim.unwrap_or(d.end_trim),
            corner_style: cut.corner_style.unwrap_or(d.corner_style),
            ..d
        };
        p.hardware = self.hardware.clone();
        p.stock = self.stock.clone();
        p.sheets = self.sheets.clone();
        p.materials = self.materials.clone();
        p.panels = self.panels.clone();
        p
    }

    /// The project this file describes. A door past the end of its wall
    /// still opens, for framing to report; a porch against no building
    /// doesn't.
    pub fn to_project(&self) -> Result<Project, String> {
        to_project_leniently(&self.design(), &self.base()).map_err(|notes| {
            notes
                .iter()
                .map(|n| format!("{}: {}", n.path, n.message))
                .collect::<Vec<_>>()
                .join("; ")
        })
    }

    /// The file for `project`, leaving out every default.
    pub fn from_project(project: &Project) -> Result<ProjectFile, String> {
        let design = compact_design(project)?;
        let d = Rules::default();
        let r = &project.rules;
        let cutting = Cutting {
            kerf: (r.kerf != d.kerf).then_some(r.kerf),
            end_trim: (r.end_trim != d.end_trim).then_some(r.end_trim),
            corner_style: (r.corner_style != d.corner_style).then_some(r.corner_style),
        };
        let empty =
            cutting.kerf.is_none() && cutting.end_trim.is_none() && cutting.corner_style.is_none();
        Ok(ProjectFile {
            schema: Version::V1,
            name: project.name.clone(),
            on_hand: project.on_hand.clone(),
            framing: design.framing,
            cutting: (!empty).then_some(cutting),
            structures: design.structures,
            hardware: project.hardware.clone(),
            stock: project.stock.clone(),
            sheets: project.sheets.clone(),
            materials: project.materials.clone(),
            panels: project.panels.clone(),
        })
    }
}

/// Whether `text` is a file in the schema's shape rather than one from
/// before it.
pub fn is_schema_file(text: &str) -> bool {
    text.parse::<toml::Table>()
        .map(|t| t.contains_key("schema"))
        .unwrap_or(false)
}

/// Reads a project file in either shape.
pub fn load_project(text: &str) -> Result<Project, String> {
    if is_schema_file(text) {
        let file: ProjectFile = toml::from_str(text).map_err(|e| e.to_string())?;
        file.to_project()
    } else {
        Project::from_toml(text).map_err(|e| e.to_string())
    }
}

/// Writes `project` as a project file in the schema's shape. The few
/// projects the schema can't hold yet (a floor with no building, say) are
/// written in the old shape instead, so nothing is lost.
pub fn save_project(project: &Project) -> Result<String, String> {
    if let Ok(file) = ProjectFile::from_project(project) {
        if let Ok(text) = toml::to_string_pretty(&file).map(|t| tidy(&t)) {
            // Only if it reads back as the same project.
            if load_project(&text).as_ref() == Ok(project) {
                return Ok(text);
            }
        }
    }
    project.to_toml().map_err(|e| e.to_string())
}

/// Small tables like `place` and `against` written inline, and lists on one
/// line, the way a person writes the file.
fn tidy(text: &str) -> String {
    let Ok(mut doc) = text.parse::<toml_edit::DocumentMut>() else {
        return text.to_string();
    };
    tidy_table(doc.as_table_mut());
    doc.to_string()
}

fn tidy_table(t: &mut toml_edit::Table) {
    for (mut key, item) in t.iter_mut() {
        let inline = matches!(key.get(), "place" | "against");
        if inline {
            key.leaf_decor_mut().set_suffix(" ");
        }
        match item {
            toml_edit::Item::Table(sub) if inline => {
                let mut flat = std::mem::take(sub).into_inline_table();
                flat.fmt();
                let mut v = toml_edit::Value::InlineTable(flat);
                tidy_value(&mut v);
                v.decor_mut().set_prefix(" ");
                *item = toml_edit::Item::Value(v);
            }
            toml_edit::Item::Table(sub) => tidy_table(sub),
            toml_edit::Item::ArrayOfTables(list) => list.iter_mut().for_each(tidy_table),
            toml_edit::Item::Value(v) => {
                if let toml_edit::Value::Array(a) = v {
                    a.fmt();
                }
                tidy_value(v);
            }
            _ => {}
        }
    }
}

/// Lengths like `7' 3"` written as `"7' 3\""`, as the examples do, rather
/// than in triple quotes.
fn tidy_value(v: &mut toml_edit::Value) {
    match v {
        toml_edit::Value::String(f) if f.value().contains('"') && f.value().contains('\'') => {
            let text = f.value().replace('\\', "\\\\").replace('"', "\\\"");
            let decor = f.decor().clone();
            if let Ok(toml_edit::Value::String(mut plain)) = format!("\"{text}\"").parse() {
                *plain.decor_mut() = decor;
                *f = plain;
            }
        }
        toml_edit::Value::Array(a) => a.iter_mut().for_each(tidy_value),
        toml_edit::Value::InlineTable(t) => t.iter_mut().for_each(|(_, v)| tidy_value(v)),
        _ => {}
    }
}
