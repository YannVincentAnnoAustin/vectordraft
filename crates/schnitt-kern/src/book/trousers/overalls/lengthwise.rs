//! A close overall with a seam from the neckline down to the hem: it takes up the darts at the bust and at the
//! waist and runs on in the crease. The straps are cut in one with the side parts.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use super::half::{Diamond, Edges, Half, NEARER, strap};
use super::v_front::bust;
use crate::book::darts::shared::{Res, said};
use crate::book::shape::torso::level;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::flat::Cone;
use crate::lay_on::run::{arrives, at, chain, close, curve, end, far_along, hit, long, part, pulled, pulled_at_start, start, straight};
use crate::shape::{Line, backwards};

pub const KEY: &str = "lengthSeam";

const NECK: [&str; 2] = ["Click the neck of the overall's front", "Click the neck of the overall's back"];
const DART: &str = "Front and back need a dart at the waist that is one line around: join the darts of trousers and bodice first";
/// The knee is this far above the hem, or at this part of the leg when that is less (cm).
const KNEE: f64 = 41.0;
const KNEE_PART: f64 = 0.6;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Overall with Lengthwise Seams",
        chapter: CHAPTER,
        about: "A seam runs from the neckline over the bust and the waist down to the hem and takes up the darts; the neckline is square, the straps are wide.",
        asks: vec![Ask::one(Pick::Seam, "Neck of the overall's front"), Ask::one(Pick::Seam, "Neck of the overall's back")],
        fields: vec![
            Field::cm("neckDeep", "Neckline Deeper in Front by", 12.0, 2.0, 25.0),
            Field::cm("strapFrom", "Strap Begins beside the Neck by", 7.5, 1.0, 14.0),
            Field::cm("strapWide", "Width of the Shoulder Strap", 5.0, 1.5, 12.0),
            Field::cm("backDeep", "Neckline Deeper Behind by", 24.0, 2.0, 35.0),
            Field::cm("backHalf", "Half the Neckline Behind", 12.5, 5.0, 18.0),
            Field::cm("holeLow", "Armhole Deeper by", 2.5, 0.0, 6.0),
            Field::cm("beside", "Seam beside the Bust by", 1.0, 0.0, 3.0),
            Field::cm("dartIn", "Back Dart Nearer to the Centre by", 1.5, 0.0, 4.0),
        ],
    }
}

/// A line through these places, smooth in each of them.
fn through(all: &[Point], first: Vec2, last: Vec2) -> Line {
    let count = all.len();
    let way = |i: usize| {
        if i == 0 {
            return first;
        }
        match (all.get(i - 1), all.get(i), all.get(i + 1)) {
            (Some(a), Some(b), Some(c)) => {
                // The nearer place says more about the way.
                let (v, w) = (*b - *a, *c - *b);
                (v.normalize() * w.hypot() + w.normalize() * v.hypot()).normalize()
            }
            _ => last,
        }
    };
    let bits: Vec<Line> = (1..count).filter_map(|i| Some(curve(*all.get(i - 1)?, way(i - 1), *all.get(i)?, way(i)))).collect();
    chain(&bits.iter().collect::<Vec<_>>())
}

/// The seam below the waist dart: into the crease at the knee, and down to the hem.
fn below(h: &Half<'_>, low: Point) -> Line {
    let hem = h.run(Edges::Hem);
    let foot = at(&hem, 0.5 * long(&hem)).unwrap_or_default();
    let knee = Point::new(foot.x, foot.y - KNEE.min(KNEE_PART * (foot.y - low.y)));
    chain(&[&curve(low, (knee - low).normalize(), knee, Vec2::new(0.0, 1.0)), &straight(knee, foot)])
}

/// Both halves of a piece along its new seam.
struct Halves {
    middle: Line,
    side: Line,
    /// The seam from the upper edge to the tip of the dart, on either part.
    seams: [f64; 2],
    /// Where the neckline of the middle meets the side part, and the dart's lower tip.
    marks: Vec<Point>,
    side_seam: f64,
    hole: f64,
    /// What is left of the shoulder beside the strap.
    left: f64,
    /// The strap had to move towards the neck.
    nearer: bool,
}

/// The armhole of the strap that ends at `from`, deeper at the side; and the side seam below it.
fn hole(old: &Line, side: &Line, from: Point, deeper: f64) -> Res<[Line; 2]> {
    let rest = part(side, deeper, long(side)).ok_or(NO_ROOM)?;
    let hole = pulled(&pulled_at_start(old, from - start(old)), start(&rest) - end(old));
    Ok([hole, rest])
}

/// The hem in two at the seam: from the side to it, and on to the inner leg.
fn hems(h: &Half<'_>) -> Res<[Line; 2]> {
    let hem = h.run(Edges::Hem);
    let half = 0.5 * long(&hem);
    Ok([part(&hem, 0.0, half).ok_or(NO_ROOM)?, part(&hem, half, long(&hem)).ok_or(NO_ROOM)?])
}

fn low_enough(d: &Diamond, y: f64) -> Res<()> {
    if d.at[0].y - y < 4.0 { Err("The neckline comes too near to the waist".into()) } else { Ok(()) }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (front, dart) = Half::of(w, 0, Edges::Neck, NECK[0])?.without_waist(w)?;
    let (back, dart_back) = Half::of(w, 1, Edges::Neck, NECK[1])?.without_waist(w)?;
    if front.base.index == back.base.index {
        return Err("Front and back must be two pieces".into());
    }
    let (dart, dart_back) = (dart.ok_or(DART)?, dart_back.ok_or(DART)?);
    let mut out = Outcome::default();
    let (f, mut parts) = in_front(w, &front, &dart)?;
    let (b, behind) = at_back(w, &back, &dart_back, f.left)?;
    parts.extend(behind);
    out.parts = parts;
    out.say("Seam in front down to the dart's tip, middle", f.seams[0], Unit::Cm);
    out.say("Seam in front down to the dart's tip, side, from the mark", f.seams[1], Unit::Cm);
    out.say("Seam behind down to the dart's tip, middle", b.seams[0], Unit::Cm);
    out.say("Seam behind down to the dart's tip, side", b.seams[1], Unit::Cm);
    out.say("Side seam, front", f.side_seam, Unit::Cm);
    out.say("Side seam, back", b.side_seam, Unit::Cm);
    out.say("Armhole, front and back", f.hole + b.hole, Unit::Cm);
    if f.nearer {
        out.notes.push(NEARER);
    }
    out.notes.push("Stretch the seam of the side part a little over the bust, or ease the middle in there");
    out.notes.push("To get in, the centre needs a zip that ends below the waist");
    Ok(out)
}

fn in_front(w: &Work<'_>, h: &Half<'_>, dart: &Diamond) -> Res<(Halves, Vec<Part>)> {
    let bust = bust(h, dart.at[0].y)?;
    let t = bust.tip;
    if h.darts().iter().any(|d| d.tip.distance(t) > 0.02) {
        return Err("This front has other open darts: close them or turn them to the bust first".into());
    }
    let cone = Cone::of(&h.line, t).map_err(said)?;
    let place = |p: Point| cone.place(p);
    let shoulder = h.run(Edges::Shoulder);
    let (neck, tip) = (place(start(&shoulder)), place(end(&shoulder)));
    let (from, nearer) = strap(w, tip - neck)?;
    let wide = w.get("strapWide");
    let left = (tip - neck - from - wide).max(0.0);
    let open = neck + from;
    let flat = cone.open(open, 0.0).ok_or(NO_ROOM)?;
    // The opening's edge at the middle, and the one at the strap.
    let (inner, outer) = (end(&flat.edge), start(&flat.edge));
    let centre = h.run(Edges::Centre);
    let top = at(&centre, long(&centre) - w.get("neckDeep")).ok_or(NO_ROOM)?;
    let up = (start(&h.line) - top).normalize();
    let across = Vec2::new(-up.y, up.x);
    let edge = straight(t, inner);
    let corner = hit(&edge, top, across).and_then(|cm| at(&edge, cm)).filter(|p| p.y < t.y - 1.0);
    let corner = corner.ok_or("The neckline has to stay above the bust")?;
    low_enough(dart, corner.y)?;
    let beside = t + Vec2::new(w.get("beside"), 0.0);
    let [wl, wr] = dart.at;
    let leg = below(h, dart.low);
    let middle_seam = through(&[corner, beside, wl, dart.low], (beside - corner).normalize(), (dart.low - wl).normalize());
    let side_seam = through(&[outer, beside, wr, dart.low], (beside - outer).normalize(), (dart.low - wr).normalize());
    let mark = at(&side_seam, long(&side_seam) - long(&middle_seam)).filter(|_| long(&side_seam) > long(&middle_seam) + 0.5).ok_or(NO_ROOM)?;

    let strap = flat.arc(open, open + wide).ok_or(NO_ROOM)?;
    let side = h.run(Edges::Side);
    let hem_place = place(end(&side));
    let [hole, rest] = hole(
        &flat.arc(tip, place(start(&side))).ok_or(NO_ROOM)?,
        &flat.arc(place(start(&side)), hem_place).ok_or(NO_ROOM)?,
        end(&strap),
        w.get("holeLow"),
    )?;
    let [hem_side, hem_in] = hems(h)?;
    let centre = part(&centre, 0.0, far_along(&centre, top)).ok_or(NO_ROOM)?;
    let middle = close(&[&straight(top, corner), &middle_seam, &leg, &hem_in, &h.run(Edges::Inseam), &centre]);
    let outer_part = close(&[&strap, &hole, &rest, &hem_side, &backwards(&leg), &backwards(&side_seam)]);
    let all = Halves {
        seams: [long(&middle_seam), long(&middle_seam)],
        marks: vec![mark, beside, dart.low],
        side_seam: long(&rest),
        hole: long(&hole),
        left,
        nearer,
        middle,
        side: outer_part,
    };
    let refined = |l: &Line| flat.refined(l, Affine::IDENTITY);
    let mut parts =
        vec![h.part("Vorderteil Mitte", &all.middle, &refined(&all.middle))?, h.part("Vorderteil Seite", &all.side, &refined(&all.side))?];
    marked(h, &mut parts, [&all.marks[1..], &all.marks]);
    Ok((all, parts))
}

/// The marks on the edges of both parts, on the page.
fn marked(h: &Half<'_>, parts: &mut [Part], marks: [&[Point]; 2]) {
    for (p, marks) in parts.iter_mut().zip(marks) {
        p.notches.extend(marks.iter().map(|m| h.to.inverse() * *m).filter(|m| p.outline.nearest(*m).is_some_and(|n| n.distance < 0.02)));
    }
}

fn at_back(w: &Work<'_>, h: &Half<'_>, dart: &Diamond, left: f64) -> Res<(Halves, Vec<Part>)> {
    let shoulder = h.run(Edges::Shoulder);
    let whole = long(&shoulder);
    let wide = w.get("strapWide");
    let strap = part(&shoulder, whole - left - wide, whole - left).ok_or("The shoulder of the back is too short for this strap")?;
    if h.darts().iter().any(|d| {
        d.tip.y > start(&strap).y && strap.nodes.iter().any(|n| n.p.distance(d.tip) < 0.02)
            || d.ends.iter().any(|e| strap.nearest(*e).is_some_and(|n| n.distance < 0.02))
    }) {
        return Err("The dart at the back's shoulder lies in the strap: turn it to another place first".into());
    }
    let centre = h.run(Edges::Centre);
    let top = at(&centre, long(&centre) - w.get("backDeep")).ok_or(NO_ROOM)?;
    let up = arrives(&part(&centre, 0.0, far_along(&centre, top)).ok_or(NO_ROOM)?);
    let across = Vec2::new(-up.y, up.x);
    let corner = top + across * w.get("backHalf");
    low_enough(dart, corner.y.max(top.y))?;
    // The dart nearer to the centre, and its legs led on to the neckline.
    let by = across * -w.get("dartIn");
    let ([wl, wr], low, tip) = (dart.at.map(|p| p + by), dart.low + by, dart.up + by);
    let edge = straight(top, corner);
    let mid = wl.midpoint(wr);
    let upper =
        hit(&edge, mid, tip - mid).and_then(|cm| at(&edge, cm)).ok_or("The dart at the waist does not run up to the neckline: make this wider")?;
    let leg = below(h, low);
    let middle_seam = through(&[upper, wl, low], (wl - upper).normalize(), (low - wl).normalize());
    let side_seam = through(&[upper, wr, low], (wr - upper).normalize(), (low - wr).normalize());
    // Both get the same length at the upper edge.
    let mut middle_seam = middle_seam;
    for _ in 0..4 {
        let differ = long(&side_seam) - long(&middle_seam);
        middle_seam = pulled_at_start(&middle_seam, (upper - wl).normalize() * differ);
    }
    let side = h.run(Edges::Side);
    let [hole, rest] = hole(&h.run(Edges::Armhole), &side, end(&strap), w.get("holeLow"))?;
    let [hem_side, hem_in] = hems(h)?;
    let centre = part(&centre, 0.0, far_along(&centre, top)).ok_or(NO_ROOM)?;
    let slope = (end(&strap) - start(&strap)).normalize();
    let inner = curve(corner, (up - across * 0.12).normalize(), start(&strap), Vec2::new(slope.y, -slope.x));
    if level(&hole, corner.y.min(end(&hole).y - 0.1)).is_some_and(|p| p.x < corner.x + 1.0) {
        return Err("The neckline behind comes too near to the armhole".into());
    }
    let middle = close(&[&straight(top, start(&middle_seam)), &middle_seam, &leg, &hem_in, &h.run(Edges::Inseam), &centre]);
    let outer = close(&[&straight(upper, corner), &inner, &strap, &hole, &rest, &hem_side, &backwards(&leg), &backwards(&side_seam)]);
    let all = Halves {
        seams: [long(&middle_seam), long(&side_seam)],
        marks: vec![low],
        side_seam: long(&rest),
        hole: long(&hole),
        left,
        nearer: false,
        middle,
        side: outer,
    };
    let still = |l: &Line| vec![(l.clone(), Affine::IDENTITY)];
    let mut parts = vec![h.part("Rückenteil Mitte", &all.middle, &still(&all.middle))?, h.part("Rückenteil Seite", &all.side, &still(&all.side))?];
    marked(h, &mut parts, [&all.marks, &all.marks]);
    Ok((all, parts))
}
