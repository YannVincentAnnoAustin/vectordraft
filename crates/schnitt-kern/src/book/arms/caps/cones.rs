//! Two deep folds in the cap that run out at the hem: hidden folds cut out hollow, or wings that reach over the shoulder.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{FOLD, INNER_FOLD, LAID, Res, any, arrow, bowed, drawn, eased_at, finished, mirror, on, piece_of};
use crate::book::arms::set_in::{Arm, Runs};
use crate::book::arms::walk::along;
use crate::book::arms::{CAP, swapped};
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, chain, close, end, far_along, long, start, straight};
use crate::shape::{Line, Node, backwards};

pub const KEY: &str = "coneFolds";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Sleeve with Deep Folds in the Cap",
        chapter: CHAPTER,
        about: "Two folds open from the hem to the cap, one in front and one behind; the cap stays as long as it is once they are laid.",
        asks: vec![Ask::one(Pick::Seam, CAP)],
        fields: vec![
            Field::choice("cone", "Folds", &[("deep", "Meet at the Top, Cut out Inside"), ("wings", "Beside the Cap, up to the Shoulder")]),
            Field::cm("openDeep", "Open at the Cap, Each by", 35.0, 4.0, 60.0).with("cone", 0),
            Field::cm("besideMiddle", "Folds End at the Hem beside the Middle by", 8.0, 1.0, 25.0).with("cone", 0),
            Field::cm("over", "Folds Lie Closed at the Cap for", 5.0, 1.0, 12.0).with("cone", 0),
            Field::cm("openWing", "Open at the Cap, Each by", 7.0, 1.0, 25.0).with("cone", 1),
            Field::cm("aboveFront", "Fold above the Front Notch", 3.0, 0.0, 15.0).with("cone", 1),
            Field::cm("aboveBack", "Fold above the Back Notch", 2.5, 0.0, 15.0).with("cone", 1),
            Field::cm("fromSeam", "Folds End at the Hem beside the Seam by", 10.0, 1.0, 25.0).with("cone", 1),
            Field::cm("wing", "Fold at the Shoulder, Wide on Each Side", 8.0, 2.0, 20.0).with("cone", 1),
            swapped(),
        ],
    }
}

/// One of the folds, seen from the underarm it is next to.
struct Half {
    /// The cap from the underarm to the fold, and from there to the top.
    cap: Line,
    rest: Line,
    /// Where the fold ends at the hem.
    low: Point,
    /// How the part beside the seam turns.
    by: Affine,
}

impl Half {
    fn new(cap: Line, rest: Line, low: Point, open: f64, away: Vec2) -> Res<Self> {
        let from = end(&cap);
        let half = 0.5 * open / from.distance(low);
        if half > 0.8 {
            return Err("The sleeve is too short to be opened so far: open it less".into());
        }
        let angle = 2.0 * half.asin();
        let turned = |a: f64| Affine::rotate_about(a, low);
        let by = if (turned(angle) * from - from).dot(away) > 0.0 { turned(angle) } else { turned(-angle) };
        Ok(Self { cap, rest, low, by })
    }

    /// Where the edge of the fold lies on either side, and the way up its middle.
    fn mouth(&self) -> (Point, Point, Vec2) {
        let own = end(&self.cap);
        let out = self.by * own;
        (out, own, (out.midpoint(own) - self.low).normalize())
    }

    /// The new edge from the underarm to the top with a hidden fold, and where its inner fold line ends. `deep` is how far
    /// that is from the hem.
    fn hidden(&self, over: f64, deep: f64) -> Res<(Line, Point)> {
        let (out, own, up) = self.mouth();
        let whole = long(&self.cap);
        if over > 0.8 * whole {
            return Err(NO_ROOM.into());
        }
        let last = piece_of(&self.cap, whole - over, whole)?;
        let folded = backwards(&last.turned(self.by)).turned(mirror(self.low, out));
        let from = end(&folded);
        let bottom = self.low + up * deep;
        if (from - bottom).dot(up) < 1.0 {
            return Err("The sleeve is too short for these folds, or they lie closed for too long".into());
        }
        let across = {
            let v = Vec2::new(-up.y, up.x);
            if v.dot(own - out) < 0.0 { -v } else { v }
        };
        let far = from.distance(bottom);
        let down = Line {
            nodes: vec![Node::new(from, from, from + arrives(&folded) * (0.45 * far)), Node::new(bottom, bottom - across * (0.3 * far), bottom)],
            closed: false,
        };
        let back = backwards(&down.turned(mirror(self.low, self.low + up)));
        Ok((chain(&[&self.cap.turned(self.by), &folded, &down, &back, &last]), bottom))
    }

    /// The new edge with a fold that is as high as the rest of the cap and ends straight.
    fn winged(&self, wide: f64) -> (Line, Point) {
        let (out, own, up) = self.mouth();
        let top = out.midpoint(own) + up * long(&self.rest);
        let across = {
            let v = Vec2::new(-up.y, up.x);
            if v.dot(out - own) < 0.0 { -v } else { v }
        };
        let corner = top + across * wide;
        let edge = bowed(out, corner, -across * (0.02 * out.distance(corner)));
        let other = backwards(&edge.turned(mirror(self.low, top)));
        (chain(&[&self.cap.turned(self.by), &edge, &straight(end(&edge), start(&other)), &other, &self.rest]), top)
    }

    fn lines(&self, inner: Point) -> Vec<Drawn> {
        let (out, own, _) = self.mouth();
        let low = self.low;
        vec![
            drawn(straight(out, low), FOLD, Look::Fold),
            drawn(straight(inner, low), INNER_FOLD, Look::Fold),
            drawn(straight(own, low), LAID, Look::Help),
            arrow(out.lerp(low, 0.45), own.lerp(low, 0.45)),
        ]
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?;
    if arm.is_part() {
        return Err("Use a sleeve in one piece for this".into());
    }
    let mut out = Outcome::default();
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push(crate::book::arms::fitting::DARTED);
    }
    let deep = w.count("cone") == 0;
    let Runs { cap, back, hem, front } = arm.now.clone();
    let (whole, wide) = (long(&cap), long(&hem));
    let top = along(&cap, arm.top).ok_or(NO_ROOM)?;
    let middle = far_along(&hem, arm.middle);
    let at_cap = if deep {
        [top; 2]
    } else {
        let notch = |i: usize| along(&cap, arm.notches[i]).ok_or(NO_ROOM);
        [notch(0)? + w.get("aboveFront"), notch(1)? - w.get("aboveBack")]
    };
    // The hem runs from the back to the front.
    let at_hem = if deep { [middle + w.get("besideMiddle"), middle - w.get("besideMiddle")] } else { [wide - w.get("fromSeam"), w.get("fromSeam")] };
    if at_cap[0] > top || at_cap[1] < top || at_hem[0] - at_hem[1] < 0.5 || at_hem[1] < 0.5 || at_hem[0] > wide - 0.5 {
        return Err("The folds would lie beside the sleeve: set them nearer to its middle or to its seams".into());
    }
    let open = w.get(if deep { "openDeep" } else { "openWing" });
    let to_back = arm.to_back();
    let half = |i: usize| -> Res<Half> {
        let (under, away) = if i == 0 { (0.0, -to_back) } else { (whole, to_back) };
        Half::new(piece_of(&cap, under, at_cap[i])?, piece_of(&cap, at_cap[i], top)?, on(&hem, at_hem[i])?, open, away)
    };
    let halves = [half(0)?, half(1)?];
    let mut lines = vec![];
    let mut caps = vec![];
    for (h, seam) in halves.iter().zip([&front, &back]) {
        let (cap, inner) = if deep { h.hidden(w.get("over"), long(seam))? } else { h.winged(w.get("wing")) };
        lines.extend(h.lines(inner));
        caps.push(cap);
    }
    let [f, b] = caps.as_slice() else { return Err(NO_ROOM.into()) };
    let [hf, hb] = &halves;
    let hems = [piece_of(&hem, 0.0, at_hem[1])?, piece_of(&hem, at_hem[1], at_hem[0])?, piece_of(&hem, at_hem[0], wide)?];
    let regions = vec![
        (close(&[&hf.cap, &straight(end(&hf.cap), hf.low), &hems[2], &front]), hf.by),
        (close(&[&backwards(&hb.cap), &back, &hems[0], &straight(hb.low, end(&hb.cap))]), hb.by),
        (close(&[&hf.rest, &backwards(&hb.rest), &straight(end(&hb.cap), hb.low), &hems[1], &straight(hf.low, end(&hf.cap))]), Affine::IDENTITY),
    ];
    let now = chain(&[&hems[0].turned(hb.by), &hems[1], &hems[2].turned(hf.by)]);
    // Around both ends of the folds the hem is drawn anew.
    let reach = |a: f64, b: f64| (0.45 * a.min(b)).min(6.0);
    let [r1, r2] = [reach(at_hem[1], at_hem[0] - at_hem[1]), reach(wide - at_hem[0], at_hem[0] - at_hem[1])];
    let now = eased_at(&eased_at(&now, at_hem[0], r2), at_hem[1], r1);
    let now = Runs { cap: chain(&[f, &backwards(b)]), back: back.turned(hb.by), hem: now, front: front.turned(hf.by) };
    arm.parted(regions, now);
    out.say("Cap of the sleeve", whole, Unit::Cm);
    out.say("Cap when the folds are laid", folded(&halves), Unit::Cm);
    out.say("Hem before", wide, Unit::Cm);
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = finished(&mut arm)?;
    let mouths = halves.iter().flat_map(|h| {
        let (a, b, _) = h.mouth();
        [a, b]
    });
    change.notches = mouths.collect();
    change.lines = lines;
    out.changes.push(change);
    out.notes.push(if deep {
        "Shorten the sleeve to the elbow or above it first. The cut-out edges of the folds are hidden inside: neaten them before you lay the folds"
    } else {
        "Lay both folds towards the middle: they lie on the cap up to the top"
    });
    Ok(out)
}

fn folded(halves: &[Half; 2]) -> f64 {
    halves.iter().map(|h| long(&h.cap) + long(&h.rest)).sum()
}
