//! A panel at the side of an overall's front that buttons on the back, where one gets in.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::CHAPTER;
use super::half::{Edges, Half, Moves};
use crate::book::darts::shared::{Res, said};
use crate::book::details::draw::{button, hole};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::flat::{Cone, Flat};
use crate::lay_on::run::{at, chain, close, end, far_along, long, part, pulled_at_start, start, straight};
use crate::shape::{Line, Node, backwards};
use crate::split::crossings;

pub const KEY: &str = "sidePanel";

const SIDE: &str = "Click the side seam of an overall that ends in an armhole";
/// How long a buttonhole is, and how near to the panel's new seam it may come (cm).
const HOLE: f64 = 2.0;
const BESIDE: f64 = 0.3;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Buttoned Side Panel",
        chapter: CHAPTER,
        about: "A small rounded panel is cut off the front below the armhole; it buttons on the back, so that one can get in.",
        asks: vec![Ask::one(Pick::Seam, "Side seam of the overall's front"), Ask::maybe(Pick::Seam, "Side seam of the overall's back")],
        fields: vec![
            Field::cm("panelUp", "Up along the Armhole", 7.0, 2.0, 20.0),
            Field::cm("panelDown", "Down along the Side Seam", 13.0, 5.0, 35.0),
            Field::count("buttons", "Number of Buttons", 3.0, 1.0, 8.0),
            Field::cm("first", "First Button below the Edge by", 2.5, 1.0, 8.0),
            Field::cm("apart", "Distance between the Buttons", 4.0, 1.5, 12.0),
            Field::cm("inside", "Buttons beside the Side Seam by", 1.0, 0.5, 3.0),
            Field::cm("underlap", "Underlap of the Back", 3.0, 1.5, 6.0),
        ],
    }
}

/// The seam of the panel: down from the armhole, `aslant` by so many degrees to the centre, then round into the side.
fn seam(a: Point, b: Point, aslant: f64) -> Line {
    let (wide, high) = (b.x - a.x, b.y - a.y);
    // A slanting one is rounder below, so that there is room for the buttonholes.
    let round = if aslant > 0.0 { Vec2::new(0.2 * wide, 0.9 * high) } else { Vec2::new(0.4 * wide, 0.85 * high) };
    let c = CubicBez::new(a, a + Vec2::new(-aslant.to_radians().tan(), 1.0) * (0.7 * high), a + round, b);
    Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }
}

/// The front as it lies with the dart in its side closed, down to `down` below the armhole. The edges are the armhole
/// and the side; without such a dart it is as it was.
struct Shut {
    hole: Line,
    side: Line,
    flat: Option<Flat>,
}

/// How far the dart in the side begins below the armhole, and its tip.
fn dart(h: &Half<'_>, down: f64) -> Option<(f64, Point)> {
    let side = h.run(Edges::Side);
    let on = |d: &crate::closed::OpenDart| {
        let first = d.ends.iter().map(|e| far_along(&side, *e)).fold(f64::INFINITY, f64::min);
        let lies = d.ends.iter().all(|e| side.nearest(*e).is_some_and(|n| n.distance < 0.02));
        (lies && first < down).then_some((first, d.tip))
    };
    h.darts().iter().find_map(on)
}

fn shut(h: &Half<'_>, up: f64, tip: Option<Point>) -> Res<Shut> {
    let (hole, side) = (h.run(Edges::Armhole), h.run(Edges::Side));
    let Some(tip) = tip else { return Ok(Shut { hole, side, flat: None }) };
    let cone = Cone::of(&h.line, tip).map_err(said)?;
    let under = cone.place(end(&hole));
    let from = under - up;
    let hem = h.run(Edges::Hem);
    let flat = cone.open(from, cone.place(start(&hem).midpoint(end(&hem)))).ok_or(NO_ROOM)?;
    let hole = flat.arc(from, under).ok_or(NO_ROOM)?;
    let side = flat.arc(under, cone.place(start(&hem))).ok_or(NO_ROOM)?;
    Ok(Shut { hole, side, flat: Some(flat) })
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let h = Half::of(w, 0, Edges::Side, SIDE)?;
    let (up, down) = (w.get("panelUp"), w.get("panelDown"));
    let hole_long = h.bare(Edges::Armhole);
    if up > hole_long - 2.0 || down > h.bare(Edges::Side) - 20.0 {
        return Err("The panel does not fit on the armhole and the side seam".into());
    }
    let dart = dart(&h, down);
    let lies = shut(&h, up, dart.map(|d| d.1))?;
    let (arm, side) = (part(&lies.hole, long(&lies.hole) - up, long(&lies.hole)).ok_or(NO_ROOM)?, part(&lies.side, 0.0, down).ok_or(NO_ROOM)?);
    let (a, b) = (start(&arm), end(&side));
    if b.x - a.x < 1.5 || b.y - a.y < 3.0 {
        return Err("The panel gets too narrow: draw the overall with a V-front first, or let the panel go farther up the armhole".into());
    }
    // Beside a hollow armhole straight down would leave the piece.
    let clear = |l: &Line| !crossings(l, &side).into_iter().chain(crossings(l, &arm)).any(|p| p.distance(a) > 0.05 && p.distance(b) > 0.05);
    let seams = (0..9).map(|k| seam(a, b, 5.0 * f64::from(k)));
    let seam = seams.into_iter().find(clear).ok_or("The seam of the panel would leave the front: take other measures")?;
    let panel = close(&[&arm, &side, &backwards(&seam)]);

    // What is left of the front, with the dart open again where the seam runs over it.
    let arm_whole = h.run(Edges::Armhole);
    let above = part(&arm_whole, 0.0, far_along(&arm_whole, spot(&arm_whole, up, &h)?)).ok_or(NO_ROOM)?;
    let old_side = h.run(Edges::Side);
    let rest = part(&old_side, long(&old_side) - (h.bare(Edges::Side) - down), long(&old_side)).ok_or(NO_ROOM)?;
    let around = [h.run(Edges::Hem), h.run(Edges::Inseam), h.run(Edges::Centre), h.run(Edges::Neck), h.run(Edges::Shoulder)];
    let [hem, inseam, centre, neck, shoulder] = &around;
    let (new_seam, moves) = match (&lies.flat, dart) {
        (Some(flat), Some((first, tip))) => {
            let joint = at(&side, first).ok_or(NO_ROOM)?;
            let ray = straight(tip, joint);
            let x = crossings(&seam, &ray).into_iter().next().ok_or("The dart at the side ends within the panel: close it first")?;
            let cm = far_along(&seam, x);
            let back = opening(flat, end(&above), start(&seam));
            let (one, two) = (part(&seam, 0.0, cm).ok_or(NO_ROOM)?.turned(back), part(&seam, cm, long(&seam)).ok_or(NO_ROOM)?);
            (chain(&[&one, &straight(end(&one), tip), &straight(tip, start(&two)), &two]), flat.refined(&panel, Affine::IDENTITY))
        }
        _ => (seam.clone(), vec![(panel.clone(), Affine::IDENTITY)] as Moves),
    };
    let new_seam = pulled_at_start(&new_seam, end(&above) - start(&new_seam));
    let new = close(&[neck, shoulder, &above, &new_seam, &rest, hem, inseam, centre]);
    let mut out = Outcome::default();
    out.changes.push(h.change(&new, &vec![(h.line.clone(), Affine::IDENTITY)])?);

    // The buttons, from the edge at the armhole down.
    let inside = w.get("inside");
    let down_side = |cm: f64| -> Option<(Point, Vec2)> {
        let (p, q) = (at(&side, cm)?, at(&side, (cm + 0.1).min(long(&side))).filter(|q| q.distance(at(&side, cm).unwrap_or(*q)) > 1e-6));
        let v = q.map_or_else(|| crate::lay_on::run::arrives(&side), |q| (q - p).normalize());
        Some((p + Vec2::new(-v.y, v.x) * inside, v))
    };
    let mut buttons = vec![];
    for k in 0..w.count("buttons") {
        let cm = w.get("first") + w.get("apart") * k as f64 - rises(&arm, inside);
        let (p, v) =
            down_side(cm).filter(|_| cm < down - 0.5 && cm > 0.0).ok_or("The buttons do not fit on the panel: take fewer, or set them closer")?;
        let out_way = Vec2::new(v.y, -v.x);
        let level = straight(p, p - out_way * 40.0);
        let room = crossings(&level, &seam).into_iter().map(|q| q.distance(p)).fold(f64::INFINITY, f64::min) - BESIDE;
        if room < 0.3 {
            return Err("The last button comes too near to the seam of the panel: take fewer, or set them closer".into());
        }
        buttons.push((cm, hole(p, out_way, room.min(HOLE))));
    }
    let mut cut = h.part("Seitenteil mit Knopflöchern", &panel, &moves)?;
    cut.count = 4;
    cut.lines.extend(buttons.iter().map(|(_, l)| crate::book::Drawn { line: h.page(&l.line), name: l.name, look: l.look }));
    out.parts.push(cut);
    out.say("Seam of the panel", long(&seam), Unit::Cm);
    out.say("Side of the panel", long(&side), Unit::Cm);
    out.say("Armhole at the panel", long(&arm), Unit::Cm);
    out.say("Side seam left on the front", long(&rest), Unit::Cm);
    if w.taken(1).is_some() {
        underlap(w, &mut out, long(&rest), &buttons.iter().map(|b| b.0).collect::<Vec<_>>())?;
    } else {
        out.notes.push("Give the back an underlap beside the panel: click its side seam too");
    }
    out.notes.push("Cut the panel double and turn it, then sew it to the front");
    Ok(out)
}

/// How far the armhole runs up from the side seam to where the line of the buttons meets it.
fn rises(arm: &Line, inside: f64) -> f64 {
    let b = end(arm);
    let x = Line::polyline([(b.x - inside, b.y - 60.0), (b.x - inside, b.y + 60.0)]);
    crossings(arm, &x).into_iter().map(|p| b.y - p.y).fold(0.0, f64::max)
}

/// The place `up` from the lower end of the armhole on the piece as it is.
fn spot(hole: &Line, up: f64, h: &Half<'_>) -> Res<Point> {
    // A dart in the armhole lies higher, or the panel can't be drawn.
    let p = at(hole, long(hole) - up).ok_or(NO_ROOM)?;
    let on_leg = h.darts().iter().any(|d| d.ends.iter().any(|e| Line::polyline([*e, d.tip]).nearest(p).is_some_and(|n| n.distance < 1e-6)));
    if on_leg { Err("There is a dart in the armhole beside the panel: turn it to another place first".into()) } else { Ok(p) }
}

/// The motion that opens the dart in the side again for what lies above it.
fn opening(flat: &Flat, was: Point, is: Point) -> Affine {
    let on = |(_, m): &&(Line, Affine)| (*m * was).distance(is) < 1e-6;
    flat.parts.iter().find(on).map_or(Affine::IDENTITY, |p| p.1.inverse())
}

/// The back gets a strip beside the panel, as far up from the hem as the front was cut off.
fn underlap(w: &Work<'_>, out: &mut Outcome, below: f64, buttons: &[f64]) -> Res<()> {
    let h = Half::of(w, 1, Edges::Side, SIDE)?;
    if out.changes.iter().any(|c| c.piece == h.base.index) {
        return Err("Front and back must be two pieces".into());
    }
    let side = h.run(Edges::Side);
    let (whole, down, wide) = (long(&side), w.get("panelDown"), w.get("underlap"));
    let low = whole - below;
    if low < 2.0 {
        return Err("The side seam of the back is too short for the underlap".into());
    }
    let high = (low - down).max(0.0);
    let strip = part(&side, high, low).ok_or(NO_ROOM)?;
    let way = (end(&strip) - start(&strip)).normalize();
    let away = Vec2::new(way.y, -way.x) * wide;
    let outer = strip.turned(Affine::translate(away));
    let mut runs = vec![];
    if high > 0.02 {
        runs.push(part(&side, 0.0, high).ok_or(NO_ROOM)?);
    }
    runs.extend([straight(start(&strip), start(&outer)), outer.clone(), straight(end(&outer), end(&strip)), part(&side, low, whole).ok_or(NO_ROOM)?]);
    let around = [Edges::Hem, Edges::Inseam, Edges::Centre, Edges::Neck, Edges::Shoulder, Edges::Armhole].map(|e| h.run(e));
    runs.extend(around);
    let new = close(&runs.iter().collect::<Vec<_>>());
    let mut change = h.change(&new, &vec![(h.line.clone(), Affine::IDENTITY)])?;
    change.lines.push(crate::book::Drawn { line: h.page(&strip), name: "Seitennaht", look: crate::book::Look::Help });
    let missing = low - high - down;
    for cm in buttons.iter().map(|b| b + missing).filter(|b| *b > 0.3) {
        let (Some(p), Some(q)) = (at(&strip, cm - 0.05), at(&strip, cm + 0.05)) else { continue };
        let v = (q - p).normalize();
        let on = p.midpoint(q) + Vec2::new(v.y, -v.x) * w.get("inside");
        change.lines.extend(button(on, v).map(|d| crate::book::Drawn { line: h.page(&d.line), ..d }));
    }
    out.changes.push(change);
    out.say("Side seam of the back below the underlap", whole - low, Unit::Cm);
    out.say("Underlap of the back", low - high, Unit::Cm);
    if missing < -0.05 {
        out.notes.push("The side of the back is shorter than the panel: let its armhole or waistband end at the same height");
    }
    Ok(())
}
