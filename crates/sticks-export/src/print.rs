//! The build packet: one HTML page to print, with the shopping list and
//! hardware, every drawing on its own sheet, and the board-by-board cut list.

use std::fmt::Write;

use sticks_core::Project;
use sticks_core::{LayoutStart, MemberKind};
use sticks_cutlist::CutList;
use sticks_hardware::HardwareList;
use sticks_rules::spans::RafterLoads;
use sticks_rules::{plate_layout, plate_letter, FramedProject, FramedWall, PlateBoard};

use crate::svg::{
    building_checks_svg, deck_checks_svg, deck_details_svg, deck_notice, deck_plan_svg,
    deck_section_svg, deck_site_svg, decking_svg, floor_svg, has_deck_details, porch_deck_svg,
    porch_svg, rafter_svg, roof_svg, sheathing_svg, subfloor_svg, wall_svg, NOTICE,
};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn dollars(cents: u64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// Connectors, then boxes of fasteners, then what the catalog couldn't fit.
fn hardware_table(out: &mut String, list: &HardwareList) {
    if list.parts.is_empty() && list.warnings.is_empty() {
        return;
    }
    let price = |p: Option<u64>| p.map(dollars).unwrap_or_default();
    let _ = writeln!(
        out,
        "<h2>Hardware ({})</h2>\n<table>\n<tr><th class=\"num\">Qty</th><th>Part</th><th>For</th><th class=\"num\">Each</th><th class=\"num\">Total</th></tr>",
        esc(&list.brand)
    );
    for l in &list.parts {
        let note = l
            .note
            .as_ref()
            .map(|n| format!("; {}", esc(n)))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "<tr><td class=\"num\">{}</td><td>{} {}</td><td>{}{note}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            l.count,
            esc(&l.model),
            esc(&l.name),
            esc(&l.joints.join(", ")),
            price(l.unit_price_cents.map(u64::from)),
            price(l.total_cents)
        );
    }
    for l in &list.fasteners {
        let _ = writeln!(
            out,
            "<tr><td class=\"num\">{}</td><td>{}</td><td>{} pieces</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            l.boxes,
            esc(&l.name),
            l.count,
            price(l.box_price_cents.map(u64::from)),
            price(l.total_cents)
        );
    }
    if let Some(total) = list.total_cents {
        let _ = writeln!(
            out,
            "<tr><td></td><td><strong>Total</strong></td><td></td><td></td><td class=\"num\"><strong>{}</strong></td></tr>",
            dollars(total)
        );
    }
    out.push_str("</table>\n");
    for w in &list.warnings {
        let _ = writeln!(out, "<p class=\"problem\">{}</p>", esc(w));
    }
    let _ = writeln!(out, "<p>{}</p>", esc(sticks_hardware::NOTICE));
}

pub fn print_html(
    project: &Project,
    framed: &FramedProject,
    cl: &CutList,
    hardware: &HardwareList,
) -> String {
    let from = project.rules.layout_from;
    let name = esc(&project.name);
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{name}: build packet</title>
<style>
@page {{ size: letter landscape; margin: 0; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font: 10pt/1.35 Helvetica, Arial, sans-serif; color: #111; background: #ddd; }}
.page {{ width: 11in; height: 8.5in; margin: 0.25in auto; background: #fff; overflow: hidden; break-after: page; }}
.page > svg {{ display: block; width: 11in; height: 8.5in; }}
.text {{ padding: 0.5in; height: auto; min-height: 8.5in; }}
h1 {{ font-size: 18pt; margin: 0 0 4pt; }}
h2 {{ font-size: 12pt; margin: 14pt 0 4pt; }}
table {{ border-collapse: collapse; margin: 4pt 0; }}
th, td {{ border-bottom: 0.5pt solid #bbb; padding: 2pt 8pt 2pt 0; text-align: left; vertical-align: top; }}
td.num, th.num {{ text-align: right; }}
.boards {{ columns: 2; column-gap: 0.4in; }}
.board {{ break-inside: avoid; margin-bottom: 8pt; }}
.board h3 {{ font-size: 10pt; margin: 0 0 2pt; }}
.notice {{ color: #666; font-size: 8pt; margin-top: 12pt; }}
.problem {{ color: #a33; }}
table.plates {{ width: 100%; font-size: 9.5pt; }}
table.plates td, table.plates th {{ padding: 1pt 10pt 1pt 0; }}
table.plates td.at {{ font-weight: bold; width: 1%; white-space: nowrap; }}
table.plates tr.ro td {{ background: #e8f2ec; }}
table.plates .label {{ color: #777; font-size: 8pt; }}
.owner {{ background: #fff8e6; border: 0.75pt solid #c9a86a; padding: 6pt 8pt; }}
@media print {{ body {{ background: none; }} .page {{ margin: 0; }} }}
</style>
</head>
<body>
<section class="page text">
<h1>{name}</h1>
"#
    );
    if let Some(deck) = &project.deck {
        let notice = deck_notice(deck);
        // The second line opens with the heading, so it's bolded rather than repeated.
        let (head, rest) = notice[1].split_once(": ").unwrap_or(("", &notice[1]));
        let _ = writeln!(
            out,
            "<p class=\"owner\"><strong>{}:</strong> {} {}</p>",
            esc(head),
            esc(rest),
            esc(&notice[0])
        );
    }

    let s = cl.summary();
    let cost = s
        .total_cents
        .map(|c| format!(", {}", dollars(c)))
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "<p>{} boards and {} sheets for {} pieces, {:.1}% lumber waste{cost}. Kerf {:#}, end trim {:#}.</p>",
        s.boards, s.sheets, s.pieces, s.waste_percent, cl.kerf, cl.end_trim
    );
    let on_hand = framed.on_hand_names(&project.on_hand);
    if !on_hand.is_empty() {
        let _ = writeln!(
            out,
            "<p>Not on the shopping list, since you have it: {}.</p>",
            esc(&on_hand.join(", "))
        );
    }
    for e in framed.errors() {
        let _ = writeln!(
            out,
            "<p class=\"problem\">Left out: {}</p>",
            esc(&e.to_string())
        );
    }
    out.push_str("<h2>Shopping list</h2>\n<table>\n<tr><th class=\"num\">Qty</th><th>Size</th><th>Length</th><th class=\"num\">Each</th><th class=\"num\">Total</th></tr>\n");
    let price = |p: Option<u64>| p.map(dollars).unwrap_or_default();
    for l in cl.bom() {
        let _ = writeln!(
            out,
            "<tr><td class=\"num\">{}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            l.count,
            l.size,
            esc(&l.length.to_string()),
            price(l.unit_price_cents.map(u64::from)),
            price(l.total_cents)
        );
    }
    for l in cl.sheet_bom() {
        let _ = writeln!(
            out,
            "<tr><td class=\"num\">{}</td><td>{} sheet</td><td>{} x {}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            l.count,
            esc(&format!("{:#}", l.thickness)),
            esc(&l.width.to_string()),
            esc(&l.length.to_string()),
            price(l.unit_price_cents.map(u64::from)),
            price(l.total_cents)
        );
    }
    if let Some(total) = s.total_cents {
        let _ = writeln!(
            out,
            "<tr><td></td><td><strong>Total</strong></td><td></td><td></td><td class=\"num\"><strong>{}</strong></td></tr>",
            dollars(total)
        );
    }
    out.push_str("</table>\n");
    hardware_table(&mut out, hardware);
    if !cl.too_long.is_empty() {
        out.push_str("<h2 class=\"problem\">Longer than any stock board</h2>\n<table>\n");
        for p in &cl.too_long {
            let _ = writeln!(
                out,
                "<tr><td>{}</td><td>{} {}</td><td>{}</td></tr>",
                esc(&p.label),
                p.size,
                p.kind.name(),
                esc(&p.length.to_tape_string())
            );
        }
        out.push_str("</table>\n");
    }
    let mut piers = Vec::new();
    if let Some(Ok(floor)) = &framed.floor {
        piers.push(format!("{} under the floor", floor.piers.len()));
    }
    if let Some(Ok(porch)) = &framed.porch {
        match &porch.deck {
            Some(d) => piers.push(format!("{} under the porch deck", d.piers.len())),
            None => piers.push(format!("{} under the porch posts", porch.piers.len())),
        }
    }
    if let Some(Ok(d)) = &framed.deck {
        piers.push(format!("{} under the deck", d.piers.len()));
    }
    if !piers.is_empty() {
        let _ = writeln!(
            out,
            "<h2>Piers</h2>\n<p>{}; positions on the framing plans.</p>",
            piers.join(", ")
        );
    }
    if let Some(Ok(d)) = &framed.deck {
        if d.concrete.cubic_feet() > 0.0 && !project.on_hand.iter().any(|k| k == "deck framing") {
            let _ = writeln!(
                out,
                "<h2>Concrete</h2>\n<p>{} footings{}: {}.</p>",
                d.concrete.footing_count,
                if d.concrete.pad_count > 0 {
                    format!(" and {} stair pads", d.concrete.pad_count)
                } else {
                    String::new()
                },
                esc(&d.concrete.describe())
            );
        }
    }
    let mut warnings: Vec<String> = Vec::new();
    for w in framed.walls.iter().flatten() {
        warnings.extend(w.warnings.iter().map(|x| format!("Wall {}: {x}", w.id)));
    }
    if let Some(Ok(f)) = &framed.floor {
        warnings.extend(f.warnings.iter().map(|x| format!("Floor: {x}")));
    }
    if let Some(Ok(r)) = &framed.roof {
        warnings.extend(r.warnings.iter().map(|x| format!("Roof: {x}")));
    }
    if let Some(Ok(p)) = &framed.porch {
        warnings.extend(p.warnings.iter().map(|x| format!("Porch: {x}")));
        if let Some(d) = &p.deck {
            warnings.extend(d.warnings.iter().map(|x| format!("Porch deck: {x}")));
        }
    }
    if let Some(Ok(s)) = &framed.sheathing {
        warnings.extend(s.warnings.iter().map(|x| format!("Sheathing: {x}")));
    }
    warnings.extend(framed.checks.iter().filter(|c| !c.ok).map(|c| {
        format!(
            "Code check failed: {}: {} (allowed: {}; {})",
            c.item, c.actual, c.allowed, c.source
        )
    }));
    if let Some(Ok(d)) = &framed.deck {
        warnings.extend(d.warnings.iter().map(|x| format!("Deck: {x}")));
        warnings.extend(d.checks.iter().filter(|c| !c.ok).map(|c| {
            format!(
                "Deck check failed: {}: {} (allowed: {})",
                c.item, c.actual, c.allowed
            )
        }));
    }
    if !warnings.is_empty() {
        out.push_str("<h2>Worth a second look</h2>\n<ul>\n");
        for w in warnings {
            let _ = writeln!(out, "<li>{}</li>", esc(&w));
        }
        out.push_str("</ul>\n");
    }
    let notice = match &project.deck {
        Some(deck) => deck_notice(deck).join(" "),
        None => NOTICE.to_string(),
    };
    let _ = writeln!(out, "<p class=\"notice\">{}</p>\n</section>", esc(&notice));

    let mut page = |class: &str, body: String| {
        let _ = writeln!(out, "<section class=\"{class}\">\n{body}</section>");
    };
    if let (Some(Ok(d)), Some(deck)) = (&framed.deck, &project.deck) {
        page("page", deck_checks_svg(&project.name, deck, d));
        page("page", deck_plan_svg(&project.name, deck, d, from));
        page("page", deck_section_svg(&project.name, deck, d));
        if has_deck_details(d) {
            page("page", deck_details_svg(&project.name, deck, d));
        }
        if let Some(svg) = deck_site_svg(&project.name, deck, d) {
            page("page", svg);
        }
        page("page", decking_svg(&project.name, deck, d));
    }
    if !framed.checks.is_empty() {
        let loads = RafterLoads::for_project(project).describe();
        page(
            "page",
            building_checks_svg(&project.name, &loads, &framed.checks),
        );
    }
    for w in framed.walls.iter().flatten() {
        page("page", wall_svg(&project.name, w, from));
        page("page text", plates_html(&project.name, w, from));
    }
    if let Some(Ok(floor)) = &framed.floor {
        page("page", floor_svg(&project.name, floor, from));
        page("page", subfloor_svg(&project.name, floor));
    }
    if let Some(Ok(roof)) = &framed.roof {
        page("page", roof_svg(&project.name, roof, from));
        for r in &roof.rafters {
            page("page", rafter_svg(&project.name, r, framed.rafter_check(r)));
        }
    }
    if let Some(Ok(porch)) = &framed.porch {
        page("page", porch_svg(&project.name, porch, from));
        page(
            "page",
            rafter_svg(
                &project.name,
                &porch.rafter,
                framed.rafter_check(&porch.rafter),
            ),
        );
        if let Some(svg) = porch_deck_svg(&project.name, porch, from) {
            page("page", svg);
        }
    }
    if let Some(Ok(sheathing)) = &framed.sheathing {
        for roofs in [false, true] {
            if let Some(svg) = sheathing_svg(&project.name, sheathing, roofs) {
                page("page", svg);
            }
        }
    }

    out.push_str("<section class=\"page text\">\n<h1>Cut list</h1>\n<div class=\"boards\">\n");
    for b in &cl.boards {
        let _ = writeln!(
            out,
            "<div class=\"board\"><h3>{} &middot; {} {}</h3><table>",
            esc(&b.id),
            b.size,
            esc(&b.length.to_string())
        );
        for (i, p) in b.pieces.iter().enumerate() {
            let cuts: Vec<String> = p
                .cuts
                .iter()
                .filter(|c| !matches!(c, sticks_core::Cut::Square))
                .map(|c| c.describe())
                .collect();
            let _ = writeln!(
                out,
                "<tr><td>{}.</td><td class=\"num\">{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                i + 1,
                esc(&p.length.to_tape_string()),
                esc(&p.label),
                p.kind.name(),
                esc(&cuts.join("; "))
            );
        }
        let _ = writeln!(
            out,
            "<tr><td></td><td class=\"num\">{}</td><td colspan=\"3\">offcut</td></tr></table></div>",
            esc(&format!("{:#}", b.offcut))
        );
    }
    for sheet in &cl.sheets {
        let _ = writeln!(
            out,
            "<div class=\"board\"><h3>{} &middot; {} x {} sheet</h3><table>",
            esc(&sheet.id),
            esc(&sheet.width.to_string()),
            esc(&sheet.length.to_string())
        );
        for (i, c) in sheet.pieces.iter().enumerate() {
            let _ = writeln!(
                out,
                "<tr><td>{}.</td><td class=\"num\">{}</td><td>{}</td><td>{}</td></tr>",
                i + 1,
                esc(&format!("{:#} x {:#}", c.piece.length, c.piece.width)),
                esc(&c.piece.label),
                c.piece.used_for.name()
            );
        }
        out.push_str("</table></div>\n");
    }
    out.push_str("</div>\n</section>\n</body>\n</html>\n");
    out
}

/// A wall's plate layout: each line from the layout end and the board
/// that goes on its far side, on the bottom plate and on the top.
fn plates_html(project: &str, wall: &FramedWall, from: LayoutStart) -> String {
    let p = plate_layout(wall, from);
    let end = match from {
        LayoutStart::Left => "left end",
        LayoutStart::Right => "right end",
    };
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<h1>{}: {} wall plate layout</h1>",
        esc(project),
        esc(&wall.id)
    );
    let how = if p.top_sloped {
        format!("Hook the tape on the {end} of each plate. The top plate follows the roof slope, so its marks are measured along it and come out longer than the bottom plate's: mark each plate on its own.")
    } else {
        format!("Lay the top plate on the bottom plate, ends flush at the {end}, and mark both at once.")
    };
    let _ = writeln!(
        out,
        "<p>{how} Square a line at each measurement and write the letter on the far side of it, away from the {end}, where the board stands: <strong>X</strong> stud, <strong>K</strong> king stud, <strong>J</strong> jack stud, <strong>C</strong> cripple.</p>"
    );
    let board = |b: &Option<PlateBoard>| match b {
        Some(b) => format!(
            "<strong>{}</strong> {} <span class=\"label\">{}</span>",
            plate_letter(b.kind),
            b.kind.name(),
            esc(&b.label)
        ),
        None => "&mdash;".to_string(),
    };
    // Lines and rough opening edges, in order along the plate.
    let mut rows: Vec<(sticks_core::Length, u8, String)> = Vec::new();
    for m in &p.marks {
        let row = if p.top_sloped {
            let at = |b: &Option<PlateBoard>, l: sticks_core::Length| {
                if b.is_some() {
                    format!("{l:#}")
                } else {
                    String::new()
                }
            };
            format!(
                "<tr><td class=\"num at\">{}</td><td>{}</td><td class=\"num at\">{}</td><td>{}</td></tr>",
                at(&m.bottom, m.at),
                board(&m.bottom),
                at(&m.top, m.top_at),
                board(&m.top)
            )
        } else {
            format!(
                "<tr><td class=\"num at\">{:#}</td><td>{}</td><td>{}</td></tr>",
                m.at,
                board(&m.bottom),
                board(&m.top)
            )
        };
        rows.push((m.at, 1, row));
    }
    let span = if p.top_sloped { 3 } else { 2 };
    for o in &p.openings {
        let (start, end) = if o.no_bottom_plate {
            (
                " No bottom plate across it.",
                " The bottom plate starts again.",
            )
        } else {
            ("", "")
        };
        for (at, what, note) in [(o.from, "starts", start), (o.to, "ends", end)] {
            rows.push((
                at,
                0,
                format!(
                    "<tr class=\"ro\"><td class=\"num at\">{at:#}</td><td colspan=\"{span}\"><strong>{}</strong> rough opening {what}.{note}</td></tr>",
                    esc(&o.name)
                ),
            ));
        }
    }
    rows.sort_by_key(|r| (r.0, r.1));
    let head = if p.top_sloped {
        format!("<tr><th class=\"num\">From {end}</th><th>Bottom plate</th><th class=\"num\">Along the slope</th><th>Top plate</th></tr>")
    } else {
        format!("<tr><th class=\"num\">From {end}</th><th>Bottom plate</th><th>Top plate</th></tr>")
    };
    let _ = writeln!(out, "<table class=\"plates\">\n{head}");
    for (_, _, row) in rows {
        let _ = writeln!(out, "{row}");
    }
    out.push_str("</table>\n");
    if !p.splices.is_empty() {
        let joints: Vec<String> = p
            .splices
            .iter()
            .map(|s| {
                let plate = match s.kind {
                    MemberKind::BottomPlate => "Bottom plate",
                    MemberKind::TopPlate => "Top plate",
                    _ => "Cap plate",
                };
                format!("{plate} at {:#}", s.at)
            })
            .collect();
        let _ = writeln!(
            out,
            "<p>Plate joints, each centered over a stud: {}.</p>",
            esc(&joints.join("; "))
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sticks_cutlist::cut_list_with_sheets;
    use sticks_rules::frame_project;

    #[test]
    fn packet_has_a_page_per_drawing() {
        let p = Project::from_toml(include_str!(
            "../../../crates/sticks-schema/tests/legacy/shed.toml"
        ))
        .unwrap();
        let framed = frame_project(&p).unwrap();
        let cl = cut_list_with_sheets(
            &framed.members(),
            &framed.sheet_pieces(),
            &p.stock,
            &p.sheets,
            &p.rules,
        )
        .unwrap();
        let joints: Vec<_> = framed
            .sections()
            .into_iter()
            .flat_map(|s| s.joints)
            .collect();
        let hw = sticks_hardware::for_project(&joints, p.hardware.as_ref());
        let html = print_html(&p, &framed, &cl, &hw);
        assert!(html.contains("<h2>Hardware (Simpson Strong-Tie)</h2>"));
        assert!(html.contains("LRU26Z"));
        // Cover, code checks, four walls and their plates, floor, subfloor, roof, rafter, porch, porch
        // rafter, deck, wall and roof sheathing, cut list.
        // Each wall's plate layout follows its drawing.
        assert_eq!(html.matches("<section class=\"page").count(), 20);
        assert!(html.contains("Code check failed: Rafter span"));
        assert!(html.contains("front wall plate layout</h1>"));
        assert!(html.contains("<strong>J</strong> jack stud"));
        assert!(html.contains("wall sheathing</td>"));
        assert!(html.contains("<h2>Shopping list</h2>"));
        assert!(html.contains("3/4&quot; sheet"));
        assert!(html.contains("birdsmouth"));
        assert!(!html.contains("Longer than any stock board"));
    }
}
