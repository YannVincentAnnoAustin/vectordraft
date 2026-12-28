//! Gathered tiers: straight strips, each a number of times as long as what it is sewn to.

use super::curve::{at_shares, closed, pt, straight};
use super::{Input, Made, MadeError, Measure, Need, Role, Set, cm, count, factor, flag, joins};

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The seam the first tier is sewn to")];
pub(super) const MEASURES: &[Measure] = &[
    cm("length", "Length of the seam", 100.0, 1.0, 2000.0),
    count("tiers", "Number of tiers", 2.0, 1.0, 8.0),
    cm("height", "Height of the first tier", 18.0, 2.0, 100.0),
    cm("taller", "Each next one taller by", 0.0, -10.0, 30.0),
    factor("gather", "Fullness of the first tier", 2.5, 1.0, 5.0),
    factor("gatherNext", "Fullness of the others", 1.7, 1.0, 5.0),
    flag("chain", "Each tier is sewn to the one above", true),
    count("panels", "Pieces per tier", 2.0, 1.0, 12.0),
];

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let seam = set.length(input)?;
    let panels = set.count("panels") as f64;
    let shares = joins(input);
    let mut above = seam;
    let mut out = vec![];
    for i in 0..set.count("tiers") {
        let height = set.get("height") + set.get("taller") * i as f64;
        let full = set.get(if i == 0 { "gather" } else { "gatherNext" });
        // Beside each other on a lining, every tier is measured from the same length.
        let long = if set.on("chain") { above * full } else { seam * full };
        above = long;
        if height < 1.0 {
            return Err(MadeError::NoRoom);
        }
        let wide = long / panels;
        let top = straight(pt(0.0, 0.0), pt(wide, 0.0));
        let outline = closed(&[
            top.clone(),
            straight(pt(wide, 0.0), pt(wide, height)),
            straight(pt(wide, height), pt(0.0, height)),
            straight(pt(0.0, height), pt(0.0, 0.0)),
        ]);
        let mut made = Made::new("Tier", outline, set.count("panels"));
        made.number = i + 1;
        let mut at: Vec<f64> = vec![0.25, 0.5, 0.75];
        if panels == 1.0 && shares.len() > 1 {
            at.clone_from(&shares);
        }
        made.notches = at_shares(&top, &at);
        // The next tier is sewn on below, and its quarters meet these.
        if set.on("chain") && i + 1 < set.count("tiers") {
            made.notches.extend([0.25, 0.5, 0.75].map(|s| pt(wide * s, height)));
        }
        if full > 1.0 {
            made.lines.push((straight(pt(0.5, 0.5), pt(wide - 0.5, 0.5)), Role::Gathering));
        }
        made.sewn = vec![top];
        out.push(made);
    }
    Ok(out)
}
