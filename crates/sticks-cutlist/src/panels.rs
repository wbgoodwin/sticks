//! Planning cabinet panels on whole sheets with guillotine cuts.
//!
//! Every cut runs edge to edge across the piece it is made in, the way a
//! table saw or a track saw cuts a sheet, so the plan can be cut as drawn.
//! Each cut loses a blade's width (kerf). Parts whose grain matters keep it
//! running the way they ask; parts marked `any`, and every part of a
//! grainless material such as MDF, may be turned to fit.
//!
//! The packer keeps each sheet as a tree of cuts. A part goes into the free
//! rectangle it fills best (least area left, then the tightest side), on any
//! sheet already open; that rectangle is split by two cuts into the part
//! and two leftovers. When nothing fits, a new sheet is opened. The plan is
//! run with the parts in several orders and three rules for which of the
//! two cuts comes first (whichever leaves the bigger leftover whole, rip
//! first, crosscut first); the one using fewest sheets wins.
//! Reading each sheet's tree top down gives the order to make the cuts.
//!
//! The shelf packer in [`crate::sheets`] still plans subfloor and sheathing.

use std::collections::BTreeMap;

use serde::Serialize;
use sticks_core::{Length, Material, Panel, PanelGrain, PanelRole, SheetGrain};

/// Edge banding bought over what the parts use, in percent.
pub const BANDING_WASTE_PERCENT: i64 = 10;

/// How the sheets are cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelOptions {
    /// Saw blade width lost on every cut. Default 1/8".
    pub kerf: Length,
    /// Trimmed off every factory edge before parts are laid out. Default 0.
    pub edge_trim: Length,
    /// Leftovers at least this big both ways are listed as offcuts to keep;
    /// smaller ones are scrap. Default 3".
    pub min_offcut: Length,
}

impl Default for PanelOptions {
    fn default() -> Self {
        PanelOptions {
            kerf: Length::from_sixteenths(2),
            edge_trim: Length::ZERO,
            min_offcut: Length::inches(3),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PanelError {
    #[error(
        "panel {label} is cut from {material}, which the project doesn't list as a [[material]]"
    )]
    UnknownMaterial { label: String, material: String },
    #[error("{material} is listed as a material more than once")]
    DuplicateMaterial { material: String },
    #[error("{0}")]
    BadPanel(String),
    #[error("kerf, edge trim and offcut size can't be negative")]
    Negative,
    #[error("a {length} x {width} sheet of {material} has nothing left after trimming its edges")]
    SheetTooSmall {
        material: String,
        length: Length,
        width: Length,
    },
    #[error("panel {label} ({length} x {width}) doesn't fit on a {sheet_length} x {sheet_width} sheet of {material}{why}")]
    PanelTooBig {
        label: String,
        material: String,
        length: Length,
        width: Length,
        sheet_length: Length,
        sheet_width: Length,
        /// Set when the panel would fit turned but its grain says not to.
        why: &'static str,
    },
}

/// Which way a saw cut runs on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CutLine {
    /// Along the sheet's length (a rip): a line at a fixed `y`.
    Rip,
    /// Across the sheet (a crosscut): a line at a fixed `x`.
    Crosscut,
}

/// One saw cut, in the order to make it. The blade's width is taken on the
/// far side of `at`, so the piece on the near side keeps its full size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SawCut {
    /// 1 for the first cut on the sheet.
    pub step: usize,
    pub line: CutLine,
    /// `y` of a rip, `x` of a crosscut, from the sheet's corner.
    pub at: Length,
    /// Where the cut starts and stops along its line; always the full
    /// extent of the piece being cut.
    pub from: Length,
    pub to: Length,
}

/// A part on its sheet. `x` runs along the sheet's length and `y` across it,
/// from one corner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlacedPanel {
    pub label: String,
    /// Which of the panel's `quantity` this is, from 1.
    pub copy: u32,
    pub role: PanelRole,
    pub x: Length,
    pub y: Length,
    /// Size along the sheet's length.
    pub along: Length,
    /// Size across the sheet.
    pub across: Length,
    /// True when the panel's length runs across the sheet.
    pub turned: bool,
}

/// A leftover big enough to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Offcut {
    pub x: Length,
    pub y: Length,
    pub along: Length,
    pub across: Length,
}

/// One whole sheet: its parts, the cuts that free them, and what's left.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PanelSheet {
    /// Sheet label for the saw, e.g. `birch-3/4-02`.
    pub id: String,
    pub material: String,
    pub thickness: Length,
    pub length: Length,
    pub width: Length,
    pub grain: SheetGrain,
    pub price_cents: Option<u32>,
    pub parts: Vec<PlacedPanel>,
    pub cuts: Vec<SawCut>,
    pub offcuts: Vec<Offcut>,
    /// Parts as a percent of the sheet's area.
    pub used_percent: f64,
}

/// A line on the shopping list: sheets of one material.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PanelSheetLine {
    pub material: String,
    pub name: String,
    pub thickness: Length,
    pub length: Length,
    pub width: Length,
    pub count: usize,
    pub unit_price_cents: Option<u32>,
    pub total_cents: Option<u64>,
}

/// Edge banding for one material's parts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BandingLine {
    pub material: String,
    /// What the banded edges add up to.
    pub length: Length,
    /// With [`BANDING_WASTE_PERCENT`] added, rounded up to a whole foot.
    pub to_buy: Length,
}

/// Every sheet for every panel, with the shopping lines.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PanelPlan {
    pub sheets: Vec<PanelSheet>,
    pub shopping: Vec<PanelSheetLine>,
    pub banding: Vec<BandingLine>,
    /// Parts as a percent of all sheets bought.
    pub used_percent: f64,
    /// Total cost, when every sheet has a price.
    pub total_cents: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: Length,
    y: Length,
    w: Length,
    h: Length,
}

impl Rect {
    fn area(self) -> i128 {
        self.w.units() as i128 * self.h.units() as i128
    }
}

/// One copy of a panel to place.
#[derive(Clone, Debug)]
struct Piece {
    panel: usize,
    copy: u32,
    /// Allowed sizes as (along the sheet, across it, turned).
    fits: Vec<(Length, Length, bool)>,
}

/// Which of the two cuts around a placed part comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Split {
    /// Whichever leaves the bigger leftover whole.
    Bigger,
    /// Always rip a strip first, as shelf packing does.
    RipFirst,
    CrosscutFirst,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Free,
    Part {
        piece: usize,
        turned: bool,
    },
    Split {
        line: CutLine,
        at: Length,
        first: usize,
        second: Option<usize>,
    },
}

#[derive(Clone, Debug)]
struct Node {
    rect: Rect,
    kind: Kind,
}

#[derive(Clone, Debug)]
struct OpenSheet {
    nodes: Vec<Node>,
}

/// Plans sheets for `panels` from `materials`, every cut a guillotine cut.
pub fn plan_panels(
    panels: &[Panel],
    materials: &[Material],
    opts: PanelOptions,
) -> Result<PanelPlan, PanelError> {
    if opts.kerf < Length::ZERO || opts.edge_trim < Length::ZERO || opts.min_offcut < Length::ZERO {
        return Err(PanelError::Negative);
    }
    for (i, m) in materials.iter().enumerate() {
        if materials[..i].iter().any(|o| o.key == m.key) {
            return Err(PanelError::DuplicateMaterial {
                material: m.key.clone(),
            });
        }
    }
    for p in panels {
        if let Some(problem) = p.problem() {
            return Err(PanelError::BadPanel(problem));
        }
        if !materials.iter().any(|m| m.key == p.material) {
            return Err(PanelError::UnknownMaterial {
                label: p.label.clone(),
                material: p.material.clone(),
            });
        }
    }

    let mut sheets = Vec::new();
    for m in materials {
        let mine: Vec<usize> = (0..panels.len())
            .filter(|&i| panels[i].material == m.key)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let usable = Rect {
            x: opts.edge_trim,
            y: opts.edge_trim,
            w: m.length - opts.edge_trim * 2,
            h: m.width - opts.edge_trim * 2,
        };
        if usable.w <= Length::ZERO || usable.h <= Length::ZERO {
            return Err(PanelError::SheetTooSmall {
                material: m.key.clone(),
                length: m.length,
                width: m.width,
            });
        }
        let mut pieces = Vec::new();
        for &i in &mine {
            let p = &panels[i];
            let fits = orientations(p, m, usable)?;
            for copy in 1..=p.quantity {
                pieces.push(Piece {
                    panel: i,
                    copy,
                    fits: fits.clone(),
                });
            }
        }
        let best = best_packing(&pieces, panels, usable, opts.kerf);
        for (n, sheet) in best.into_iter().enumerate() {
            sheets.push(finish_sheet(sheet, n + 1, m, &pieces, panels, opts));
        }
    }

    let shopping = shopping(&sheets, materials);
    let banding = banding(panels, materials);
    let sheet_area: i128 = sheets
        .iter()
        .map(|s| s.length.units() as i128 * s.width.units() as i128)
        .sum();
    let part_area: i128 = panels
        .iter()
        .map(|p| p.length.units() as i128 * p.width.units() as i128 * p.quantity as i128)
        .sum();
    let used_percent = if sheet_area == 0 {
        0.0
    } else {
        part_area as f64 * 100.0 / sheet_area as f64
    };
    let total_cents = shopping.iter().map(|l| l.total_cents).sum::<Option<u64>>();
    Ok(PanelPlan {
        sheets,
        shopping,
        banding,
        used_percent,
        total_cents,
    })
}

/// The ways `p` may lie on a sheet of `m`, as (along, across, turned).
fn orientations(
    p: &Panel,
    m: &Material,
    usable: Rect,
) -> Result<Vec<(Length, Length, bool)>, PanelError> {
    let straight = (p.length, p.width, false);
    let turned = (p.width, p.length, true);
    let free = p.grain == PanelGrain::Any || m.grain == SheetGrain::None;
    let mut all = if free {
        vec![straight, turned]
    } else {
        // The panel side that must run with the grain, and whether the
        // sheet's grain runs along its length.
        let with_length = p.grain == PanelGrain::Length;
        let sheet_along = m.grain == SheetGrain::Length;
        if with_length == sheet_along {
            vec![straight]
        } else {
            vec![turned]
        }
    };
    if p.length == p.width {
        all.truncate(1);
    }
    let fits = |(a, b, _): &(Length, Length, bool)| *a <= usable.w && *b <= usable.h;
    let ok: Vec<_> = all.iter().copied().filter(fits).collect();
    if ok.is_empty() {
        let other_fits = !free && [straight, turned].iter().any(fits);
        return Err(PanelError::PanelTooBig {
            label: p.label.clone(),
            material: m.key.clone(),
            length: p.length,
            width: p.width,
            sheet_length: usable.w,
            sheet_width: usable.h,
            why: if other_fits {
                " with its grain the way it asks; it would fit turned"
            } else {
                ""
            },
        });
    }
    Ok(ok)
}

/// Packs the pieces in several orders and keeps the plan with the fewest
/// sheets (then the fewest cuts, then the first order tried).
fn best_packing(pieces: &[Piece], panels: &[Panel], usable: Rect, kerf: Length) -> Vec<OpenSheet> {
    let size = |p: &Piece| {
        let pan = &panels[p.panel];
        (pan.length.max(pan.width), pan.length.min(pan.width))
    };
    let area = |p: &Piece| {
        let pan = &panels[p.panel];
        pan.length.units() as i128 * pan.width.units() as i128
    };
    type Order = fn(&Piece, &Piece, &dyn Fn(&Piece) -> i128, &[Panel]) -> std::cmp::Ordering;
    let orders: [Order; 5] = [
        |a, b, area, _| area(b).cmp(&area(a)),
        |a, b, _, pn| {
            let (a, b) = (&pn[a.panel], &pn[b.panel]);
            b.length.max(b.width).cmp(&a.length.max(a.width))
        },
        |a, b, _, pn| {
            let (a, b) = (&pn[a.panel], &pn[b.panel]);
            b.length.min(b.width).cmp(&a.length.min(a.width))
        },
        // Across the sheet first, as the shelf packer orders sheathing.
        |a, b, _, _| {
            b.fits[0]
                .1
                .cmp(&a.fits[0].1)
                .then(b.fits[0].0.cmp(&a.fits[0].0))
        },
        |a, b, _, _| {
            let pa = 2 * (a.fits[0].0.units() as i128 + a.fits[0].1.units() as i128);
            let pb = 2 * (b.fits[0].0.units() as i128 + b.fits[0].1.units() as i128);
            pb.cmp(&pa)
        },
    ];
    let mut best: Option<(usize, usize, Vec<OpenSheet>)> = None;
    let runs = orders
        .iter()
        .flat_map(|o| [Split::Bigger, Split::RipFirst, Split::CrosscutFirst].map(|s| (o, s)));
    for (order, split) in runs {
        let mut idx: Vec<usize> = (0..pieces.len()).collect();
        idx.sort_by(|&a, &b| {
            order(&pieces[a], &pieces[b], &area, panels)
                .then_with(|| size(&pieces[b]).cmp(&size(&pieces[a])))
                .then_with(|| a.cmp(&b))
        });
        let sheets = pack(pieces, &idx, usable, kerf, split);
        let cuts: usize = sheets
            .iter()
            .flat_map(|s| &s.nodes)
            .filter(|n| matches!(n.kind, Kind::Split { .. }))
            .count();
        let better = match &best {
            None => true,
            Some((n, c, _)) => (sheets.len(), cuts) < (*n, *c),
        };
        if better {
            best = Some((sheets.len(), cuts, sheets));
        }
    }
    best.map(|(_, _, s)| s).unwrap_or_default()
}

fn pack(
    pieces: &[Piece],
    order: &[usize],
    usable: Rect,
    kerf: Length,
    split: Split,
) -> Vec<OpenSheet> {
    let mut sheets: Vec<OpenSheet> = Vec::new();
    for &pi in order {
        let piece = &pieces[pi];
        let (si, ni, fi) = match best_spot(&sheets, 0, piece) {
            Some(spot) => spot,
            None => {
                sheets.push(OpenSheet {
                    nodes: vec![Node {
                        rect: usable,
                        kind: Kind::Free,
                    }],
                });
                // Every piece's fits were checked against an empty sheet.
                best_spot(&sheets, sheets.len() - 1, piece).expect("fits an empty sheet")
            }
        };
        place(&mut sheets[si], ni, pi, piece.fits[fi], kerf, split);
    }
    sheets
}

/// The free rectangle on sheets `from..` that `piece` fills best: least
/// area left over, then the tightest side. As (sheet, node, fit).
fn best_spot(sheets: &[OpenSheet], from: usize, piece: &Piece) -> Option<(usize, usize, usize)> {
    let mut best: Option<((i128, i64), usize, usize, usize)> = None;
    for (si, sheet) in sheets.iter().enumerate().skip(from) {
        for (ni, node) in sheet.nodes.iter().enumerate() {
            if !matches!(node.kind, Kind::Free) {
                continue;
            }
            for (fi, &(a, b, _)) in piece.fits.iter().enumerate() {
                let r = node.rect;
                if a > r.w || b > r.h {
                    continue;
                }
                let left = r.area() - a.units() as i128 * b.units() as i128;
                let side = (r.w - a).units().min((r.h - b).units());
                let score = (left, side);
                if best.as_ref().is_none_or(|(s, ..)| score < *s) {
                    best = Some((score, si, ni, fi));
                }
            }
        }
    }
    best.map(|(_, si, ni, fi)| (si, ni, fi))
}

/// Splits free node `ni` into the part and up to two leftovers.
fn place(
    sheet: &mut OpenSheet,
    ni: usize,
    piece: usize,
    fit: (Length, Length, bool),
    kerf: Length,
    split: Split,
) {
    let r = sheet.nodes[ni].rect;
    let (a, b, turned) = fit;
    // Leftovers for each order of the two cuts: rip first leaves a full
    // length strip beside the part's row; crosscut first a full width one.
    let rip_first = (
        Rect {
            x: r.x + a + kerf,
            y: r.y,
            w: r.w - a - kerf,
            h: b,
        },
        Rect {
            x: r.x,
            y: r.y + b + kerf,
            w: r.w,
            h: r.h - b - kerf,
        },
    );
    let cross_first = (
        Rect {
            x: r.x,
            y: r.y + b + kerf,
            w: a,
            h: r.h - b - kerf,
        },
        Rect {
            x: r.x + a + kerf,
            y: r.y,
            w: r.w - a - kerf,
            h: r.h,
        },
    );
    let biggest = |(p, q): (Rect, Rect)| {
        let ok = |r: Rect| {
            if r.w > Length::ZERO && r.h > Length::ZERO {
                r.area()
            } else {
                0
            }
        };
        ok(p).max(ok(q))
    };
    let rip = match split {
        Split::Bigger => biggest(rip_first) >= biggest(cross_first),
        Split::RipFirst => true,
        Split::CrosscutFirst => false,
    };

    let push = |sheet: &mut OpenSheet, rect: Rect, kind: Kind| {
        sheet.nodes.push(Node { rect, kind });
        sheet.nodes.len() - 1
    };
    let free_or_none = |sheet: &mut OpenSheet, rect: Rect| {
        (rect.w > Length::ZERO && rect.h > Length::ZERO).then(|| {
            sheet.nodes.push(Node {
                rect,
                kind: Kind::Free,
            });
            sheet.nodes.len() - 1
        })
    };
    let part = Rect {
        x: r.x,
        y: r.y,
        w: a,
        h: b,
    };
    let part_kind = Kind::Part { piece, turned };

    // The first cut splits r into a band holding the part and the rest; the
    // second cut splits the band into the part and its neighbor.
    let (first_line, first_at, band, rest, second_line, second_at, beside) = if rip {
        (
            CutLine::Rip,
            r.y + b,
            Rect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: b,
            },
            rip_first.1,
            CutLine::Crosscut,
            r.x + a,
            rip_first.0,
        )
    } else {
        (
            CutLine::Crosscut,
            r.x + a,
            Rect {
                x: r.x,
                y: r.y,
                w: a,
                h: r.h,
            },
            cross_first.1,
            CutLine::Rip,
            r.y + b,
            cross_first.0,
        )
    };
    let needs_first = if rip { b < r.h } else { a < r.w };
    let needs_second = if rip { a < r.w } else { b < r.h };

    let band_kind = if needs_second {
        let p = push(sheet, part, part_kind);
        let n = free_or_none(sheet, beside);
        Kind::Split {
            line: second_line,
            at: second_at,
            first: p,
            second: n,
        }
    } else {
        part_kind
    };
    if needs_first {
        let band_node = push(sheet, band, band_kind);
        let n = free_or_none(sheet, rest);
        sheet.nodes[ni].kind = Kind::Split {
            line: first_line,
            at: first_at,
            first: band_node,
            second: n,
        };
    } else {
        sheet.nodes[ni].kind = band_kind;
        sheet.nodes[ni].rect = band;
    }
}

fn finish_sheet(
    sheet: OpenSheet,
    n: usize,
    m: &Material,
    pieces: &[Piece],
    panels: &[Panel],
    opts: PanelOptions,
) -> PanelSheet {
    let mut parts = Vec::new();
    let mut cuts = Vec::new();
    let mut offcuts = Vec::new();
    // Top down from the root: each cut is made before the cuts inside it.
    let mut stack = vec![0usize];
    while let Some(i) = stack.pop() {
        let node = &sheet.nodes[i];
        let r = node.rect;
        match node.kind {
            Kind::Free => {
                if r.w >= opts.min_offcut && r.h >= opts.min_offcut {
                    offcuts.push(Offcut {
                        x: r.x,
                        y: r.y,
                        along: r.w,
                        across: r.h,
                    });
                }
            }
            Kind::Part { piece, turned } => {
                let p = &panels[pieces[piece].panel];
                parts.push(PlacedPanel {
                    label: p.label.clone(),
                    copy: pieces[piece].copy,
                    role: p.role,
                    x: r.x,
                    y: r.y,
                    along: r.w,
                    across: r.h,
                    turned,
                });
            }
            Kind::Split {
                line,
                at,
                first,
                second,
            } => {
                let (from, to) = match line {
                    CutLine::Rip => (r.x, r.x + r.w),
                    CutLine::Crosscut => (r.y, r.y + r.h),
                };
                cuts.push(SawCut {
                    step: cuts.len() + 1,
                    line,
                    at,
                    from,
                    to,
                });
                if let Some(s) = second {
                    stack.push(s);
                }
                stack.push(first);
            }
        }
    }
    let area = m.length.units() as f64 * m.width.units() as f64;
    let used: f64 = parts
        .iter()
        .map(|p| p.along.units() as f64 * p.across.units() as f64)
        .sum();
    PanelSheet {
        id: format!("{}-{n:02}", m.key),
        material: m.key.clone(),
        thickness: m.thickness,
        length: m.length,
        width: m.width,
        grain: m.grain,
        price_cents: m.price_cents,
        parts,
        cuts,
        offcuts,
        used_percent: used * 100.0 / area,
    }
}

fn shopping(sheets: &[PanelSheet], materials: &[Material]) -> Vec<PanelSheetLine> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for s in sheets {
        *counts.entry(&s.material).or_default() += 1;
    }
    materials
        .iter()
        .filter_map(|m| {
            let count = *counts.get(m.key.as_str())?;
            Some(PanelSheetLine {
                material: m.key.clone(),
                name: m.display_name().to_string(),
                thickness: m.thickness,
                length: m.length,
                width: m.width,
                count,
                unit_price_cents: m.price_cents,
                total_cents: m.price_cents.map(|p| p as u64 * count as u64),
            })
        })
        .collect()
}

fn banding(panels: &[Panel], materials: &[Material]) -> Vec<BandingLine> {
    materials
        .iter()
        .filter_map(|m| {
            let length: Length = panels
                .iter()
                .filter(|p| p.material == m.key)
                .map(|p| p.banding() * p.quantity as i64)
                .sum();
            if length == Length::ZERO {
                return None;
            }
            let with_waste = length.mul_div_fine(100 + BANDING_WASTE_PERCENT, 100);
            let foot = Length::feet(1).units();
            let feet = (with_waste.units() + foot - 1) / foot;
            Some(BandingLine {
                material: m.key.clone(),
                length,
                to_buy: Length::feet(feet),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheets::plan_sheets;
    use proptest::prelude::*;
    use sticks_core::{SheetPiece, SheetUse};

    fn l(s: &str) -> Length {
        s.parse().unwrap()
    }

    fn ply() -> Material {
        let mut m = Material::sheet("birch-3/4", l("23/32"));
        m.price_cents = Some(8500);
        m
    }

    fn panel(label: &str, length: &str, width: &str, qty: u32, grain: PanelGrain) -> Panel {
        let mut p = Panel::new(label, "birch-3/4", l(length), l(width));
        p.quantity = qty;
        p.grain = grain;
        p
    }

    /// Checks everything a saw can be held to: each copy placed once, inside
    /// the trimmed sheet, grain the right way, a kerf between parts, and the
    /// cuts in order each running edge to edge across one piece, ending with
    /// every part as its own piece.
    fn check(plan: &PanelPlan, panels: &[Panel], materials: &[Material], opts: PanelOptions) {
        let mut seen: BTreeMap<(String, u32), usize> = BTreeMap::new();
        for s in &plan.sheets {
            let m = materials.iter().find(|m| m.key == s.material).unwrap();
            let usable = Rect {
                x: opts.edge_trim,
                y: opts.edge_trim,
                w: m.length - opts.edge_trim * 2,
                h: m.width - opts.edge_trim * 2,
            };
            for p in &s.parts {
                *seen.entry((p.label.clone(), p.copy)).or_default() += 1;
                let pan = panels.iter().find(|q| q.label == p.label).unwrap();
                assert_eq!(pan.material, s.material);
                let (a, b) = if p.turned {
                    (pan.width, pan.length)
                } else {
                    (pan.length, pan.width)
                };
                assert_eq!((p.along, p.across), (a, b), "{} size", p.label);
                assert!(p.x >= usable.x && p.y >= usable.y, "{} inside", p.label);
                assert!(p.x + p.along <= usable.x + usable.w, "{} inside", p.label);
                assert!(p.y + p.across <= usable.y + usable.h, "{} inside", p.label);
                let free = pan.grain == PanelGrain::Any || m.grain == SheetGrain::None;
                if !free && pan.length != pan.width {
                    let grain_along_x = m.grain == SheetGrain::Length;
                    let length_along_x = !p.turned;
                    let wants_length = pan.grain == PanelGrain::Length;
                    assert_eq!(
                        length_along_x == grain_along_x,
                        wants_length,
                        "{} grain",
                        p.label
                    );
                }
            }
            for (i, p) in s.parts.iter().enumerate() {
                for q in &s.parts[i + 1..] {
                    let apart = p.x + p.along + opts.kerf <= q.x
                        || q.x + q.along + opts.kerf <= p.x
                        || p.y + p.across + opts.kerf <= q.y
                        || q.y + q.across + opts.kerf <= p.y;
                    assert!(apart, "{} and {} overlap or share a kerf", p.label, q.label);
                }
            }
            // Replay the cuts.
            let mut pieces = vec![usable];
            for c in &s.cuts {
                let hit: Vec<usize> = (0..pieces.len())
                    .filter(|&i| {
                        let r = pieces[i];
                        match c.line {
                            CutLine::Rip => {
                                c.from == r.x && c.to == r.x + r.w && r.y < c.at && c.at < r.y + r.h
                            }
                            CutLine::Crosscut => {
                                c.from == r.y && c.to == r.y + r.h && r.x < c.at && c.at < r.x + r.w
                            }
                        }
                    })
                    .collect();
                assert_eq!(
                    hit.len(),
                    1,
                    "cut {} must run across exactly one piece",
                    c.step
                );
                let r = pieces.remove(hit[0]);
                let (near, far) = match c.line {
                    CutLine::Rip => (
                        Rect { h: c.at - r.y, ..r },
                        Rect {
                            y: c.at + opts.kerf,
                            h: r.y + r.h - c.at - opts.kerf,
                            ..r
                        },
                    ),
                    CutLine::Crosscut => (
                        Rect { w: c.at - r.x, ..r },
                        Rect {
                            x: c.at + opts.kerf,
                            w: r.x + r.w - c.at - opts.kerf,
                            ..r
                        },
                    ),
                };
                pieces.push(near);
                if far.w > Length::ZERO && far.h > Length::ZERO {
                    pieces.push(far);
                }
            }
            for p in &s.parts {
                let r = Rect {
                    x: p.x,
                    y: p.y,
                    w: p.along,
                    h: p.across,
                };
                assert!(pieces.contains(&r), "{} is not freed by the cuts", p.label);
            }
            for o in &s.offcuts {
                let r = Rect {
                    x: o.x,
                    y: o.y,
                    w: o.along,
                    h: o.across,
                };
                assert!(pieces.contains(&r), "offcut is not freed by the cuts");
            }
        }
        for p in panels {
            for copy in 1..=p.quantity {
                assert_eq!(
                    seen.get(&(p.label.clone(), copy)),
                    Some(&1),
                    "{} #{copy}",
                    p.label
                );
            }
        }
        let placed: usize = plan.sheets.iter().map(|s| s.parts.len()).sum();
        assert_eq!(
            placed,
            panels.iter().map(|p| p.quantity as usize).sum::<usize>()
        );
    }

    #[test]
    fn a_base_cabinet_plans_with_kerf_and_grain() {
        let mut back = Panel::new("B1-back", "mdf-1/4", l("23-1/2"), l("30"));
        back.grain = PanelGrain::Any;
        back.role = PanelRole::Back;
        let mut side = panel("B1-side", "34-1/2", "23-1/4", 2, PanelGrain::Length);
        side.band_length_edges = 1;
        let mut bottom = panel("B1-bottom", "22-9/16", "23-1/4", 1, PanelGrain::Length);
        bottom.band_length_edges = 1;
        let panels = vec![
            side,
            bottom,
            panel("B1-stretcher", "22-9/16", "4", 2, PanelGrain::Length),
            panel("B1-front", "23-7/8", "9-15/16", 3, PanelGrain::Length),
            back,
        ];
        let mut mdf = Material::sheet("mdf-1/4", l("1/4"));
        mdf.grain = SheetGrain::None;
        let materials = vec![ply(), mdf];
        let opts = PanelOptions::default();
        let plan = plan_panels(&panels, &materials, opts).unwrap();
        check(&plan, &panels, &materials, opts);
        assert_eq!(plan.shopping.len(), 2);
        assert_eq!(plan.shopping[0].count, 1);
        assert_eq!(plan.shopping[0].total_cents, Some(8500));
        assert_eq!(plan.shopping[1].total_cents, None);
        assert_eq!(plan.total_cents, None);
        // Two sides at 34-1/2" plus a bottom at 22-9/16", plus 10%, is 9'.
        assert_eq!(plan.banding[0].length, l("91-9/16"));
        assert_eq!(plan.banding[0].to_buy, Length::feet(9));
        assert_eq!(plan.sheets[0].id, "birch-3/4-01");
        assert!(plan.sheets[0].offcuts.iter().any(|o| o.across >= l("12")));
    }

    #[test]
    fn grain_keeps_parts_from_turning() {
        // Three 40" x 30" parts: one per sheet with the grain along the 40",
        // but they would pair up turned (30" + 30" along, 40" across).
        let mut materials = vec![ply()];
        materials[0].width = l("80");
        let panels = vec![panel("P", "40", "30", 3, PanelGrain::Length)];
        let opts = PanelOptions {
            kerf: Length::ZERO,
            ..Default::default()
        };
        let plan = plan_panels(&panels, &materials, opts).unwrap();
        check(&plan, &panels, &materials, opts);
        assert!(plan.sheets.iter().flat_map(|s| &s.parts).all(|p| !p.turned));

        let loose = vec![panel("P", "40", "30", 3, PanelGrain::Any)];
        let plan2 = plan_panels(&loose, &materials, opts).unwrap();
        check(&plan2, &loose, &materials, opts);
        assert!(plan2.sheets.len() <= plan.sheets.len());
    }

    #[test]
    fn cross_grain_parts_turn() {
        // Grain along the width: the part's length runs across the sheet.
        let panels = vec![panel("D", "40", "10", 1, PanelGrain::Width)];
        let plan = plan_panels(&panels, &[ply()], PanelOptions::default()).unwrap();
        assert!(plan.sheets[0].parts[0].turned);
        check(&plan, &panels, &[ply()], PanelOptions::default());
    }

    #[test]
    fn kerf_is_taken_between_parts() {
        // Four 24" x 48" parts fill a 4x8 exactly with no kerf; with a 1/8"
        // blade the fourth no longer fits.
        let panels = vec![panel("Q", "24", "48", 4, PanelGrain::Length)];
        let tight = PanelOptions {
            kerf: Length::ZERO,
            ..Default::default()
        };
        let plan = plan_panels(&panels, &[ply()], tight).unwrap();
        assert_eq!(plan.sheets.len(), 1);
        assert!(plan.sheets[0].offcuts.is_empty());
        check(&plan, &panels, &[ply()], tight);
        let opts = PanelOptions::default();
        let plan = plan_panels(&panels, &[ply()], opts).unwrap();
        assert_eq!(plan.sheets.len(), 2);
        check(&plan, &panels, &[ply()], opts);
        // Three cuts free three parts on the first sheet; the last part
        // runs to the sheet's edge.
        assert_eq!(plan.sheets[0].cuts.len(), 3);
        assert!(plan.sheets[0]
            .cuts
            .iter()
            .all(|c| c.line == CutLine::Crosscut));
    }

    #[test]
    fn edge_trim_shrinks_the_sheet() {
        let panels = vec![panel("W", "96", "48", 1, PanelGrain::Length)];
        let opts = PanelOptions {
            edge_trim: l("1/4"),
            ..Default::default()
        };
        let err = plan_panels(&panels, &[ply()], opts).unwrap_err();
        assert!(err.to_string().contains("doesn't fit"), "{err}");
        let p = vec![panel("W", "95-1/2", "47-1/2", 1, PanelGrain::Length)];
        let plan = plan_panels(&p, &[ply()], opts).unwrap();
        assert!(plan.sheets[0].cuts.is_empty());
        assert_eq!(plan.sheets[0].parts[0].x, l("1/4"));
    }

    #[test]
    fn errors_name_the_part() {
        let p = vec![panel("TALL", "50", "40", 1, PanelGrain::Width)];
        let err = plan_panels(&p, &[ply()], PanelOptions::default()).unwrap_err();
        assert!(err.to_string().contains("TALL"), "{err}");
        assert!(err.to_string().contains("would fit turned"), "{err}");

        let mut q = panel("Q", "10", "10", 1, PanelGrain::Length);
        q.material = "oak".into();
        let err = plan_panels(&[q], &[ply()], PanelOptions::default()).unwrap_err();
        assert!(matches!(err, PanelError::UnknownMaterial { .. }), "{err}");

        let err = plan_panels(&[], &[ply(), ply()], PanelOptions::default()).unwrap_err();
        assert!(matches!(err, PanelError::DuplicateMaterial { .. }));

        let mut opts = PanelOptions::default();
        opts.kerf = -opts.kerf;
        assert_eq!(plan_panels(&[], &[ply()], opts), Err(PanelError::Negative));
    }

    #[test]
    fn metric_parts_stay_exact() {
        // 32 mm system shelf strips: 18 x 537 mm parts.
        let mut m = Material::sheet("euro-18", Length::mm(18));
        m.length = Length::mm(2440);
        m.width = Length::mm(1220);
        let mut p = Panel::new("S", "euro-18", Length::mm(537), Length::mm(300));
        p.quantity = 12;
        let opts = PanelOptions {
            kerf: Length::mm(3),
            ..Default::default()
        };
        let plan = plan_panels(&[p.clone()], &[m.clone()], opts).unwrap();
        check(&plan, &[p], &[m], opts);
        // 4 parts along (4 x 537 + 3 x 3 = 2157 mm), 3 rows (3 x 300 + 2 x 3).
        assert_eq!(plan.sheets.len(), 1);
        assert!(plan.sheets[0].parts.iter().any(|q| q.x == Length::mm(540)));
    }

    #[test]
    fn the_sample_cabinets_plan_on_four_sheets() {
        let p = sticks_core::Project::from_toml(include_str!(
            "../../../crates/sticks-schema/tests/legacy/panels.toml"
        ))
        .unwrap();
        let opts = PanelOptions {
            kerf: p.rules.kerf,
            ..Default::default()
        };
        let plan = plan_panels(&p.panels, &p.materials, opts).unwrap();
        check(&plan, &p.panels, &p.materials, opts);
        let counts: Vec<usize> = plan.shopping.iter().map(|l| l.count).collect();
        assert_eq!(counts, [2, 1, 1]);
        assert_eq!(plan.total_cents, Some(2 * 8500 + 6200 + 1800));
    }

    /// A tiny deterministic generator, so the comparison below is the same
    /// on every run.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % n
        }
    }

    #[test]
    fn plans_no_more_sheets_than_the_shelf_packer() {
        // Same pieces, no kerf, no turning: the shelf packer's own terms.
        let mut rng = Lcg(7);
        let (mut ours, mut shelves) = (0, 0);
        for set in 0..200 {
            let n = 3 + rng.next(25) as usize;
            let mut panels = Vec::new();
            let mut pieces = Vec::new();
            for i in 0..n {
                let len = Length::inches(4 + rng.next(93) as i64);
                let wid = Length::inches(2 + rng.next(47) as i64);
                let label = format!("P{set}-{i}");
                panels.push(Panel::new(&label, "birch-3/4", len, wid));
                pieces.push(SheetPiece {
                    label,
                    used_for: SheetUse::Subfloor,
                    thickness: l("23/32"),
                    length: len,
                    width: wid,
                });
            }
            let opts = PanelOptions {
                kerf: Length::ZERO,
                ..Default::default()
            };
            let plan = plan_panels(&panels, &[ply()], opts).unwrap();
            check(&plan, &panels, &[ply()], opts);
            let old = plan_sheets(&pieces, &[]).unwrap();
            assert!(
                plan.sheets.len() <= old.len(),
                "set {set}: {} sheets against the shelf packer's {}",
                plan.sheets.len(),
                old.len()
            );
            ours += plan.sheets.len();
            shelves += old.len();
        }
        assert!(ours < shelves, "{ours} sheets against {shelves}");
    }

    fn arb_panel() -> impl Strategy<Value = (i64, i64, u32, u8)> {
        (8i64..(96 * 64), 8i64..(48 * 64), 1u32..4, 0u8..3)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(200))]
        #[test]
        fn every_plan_can_be_cut(
            parts in prop::collection::vec(arb_panel(), 1..20),
            kerf in 0i64..17,
            trim in 0i64..9,
            sheet_grain in 0u8..3,
        ) {
            let mut m = ply();
            m.grain = [SheetGrain::Length, SheetGrain::Width, SheetGrain::None][sheet_grain as usize];
            let opts = PanelOptions {
                kerf: Length::from_sixty_fourths(kerf),
                edge_trim: Length::from_sixty_fourths(trim),
                ..Default::default()
            };
            let grains = [PanelGrain::Length, PanelGrain::Width, PanelGrain::Any];
            let mut panels = Vec::new();
            for (i, (a, b, q, g)) in parts.into_iter().enumerate() {
                let mut p = Panel::new(
                    &format!("P{i}"),
                    "birch-3/4",
                    Length::from_sixty_fourths(a),
                    Length::from_sixty_fourths(b),
                );
                p.quantity = q;
                p.grain = grains[g as usize];
                panels.push(p);
            }
            match plan_panels(&panels, &[m.clone()], opts) {
                Ok(plan) => check(&plan, &panels, &[m], opts),
                Err(PanelError::PanelTooBig { .. }) => {}
                Err(e) => prop_assert!(false, "{e}"),
            }
        }
    }
}
