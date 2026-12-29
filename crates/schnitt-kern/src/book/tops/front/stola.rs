//! A deep fold that lies round the neck like a stole: the upper back is cut in one with the front and turned
//! about the armhole, and a narrow band stays along the neck.

use kurbo::{Affine, Point};

use super::bust::{Bust, Moves, Open, REACH, notch_on};
use super::cuts::{arc, dot, region};
use super::gather::noted;
use super::wrap::OVER;
use super::{BUST, FRONT};
use crate::book::darts::shared::{Res, kept, on_cloth, said};
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::{Bit, Join, outline};
use crate::closed::open_darts;
use crate::flat::{Cone, Flat};
use crate::lay_on::run::{at, chain, curve, end, leaves, long, part, right, solve, start, straight};
use crate::shape::{Line, backwards};

/// The dart of the shoulder blade opens into the neck this far from the shoulder meanwhile (cm).
const TURNED: f64 = 2.0;

pub fn kind() -> Kind {
    Kind {
        key: "stolePleat",
        label: "Deep Pleat round the Neck",
        chapter: BUST,
        about: "Cuts the upper back in one with the front and lays a deep fold from the armhole over the shoulder round the neck, with a narrow band under it.",
        asks: vec![Ask::one(Pick::Piece, FRONT), Ask::one(Pick::Piece, "Back, half, with an open dart in the shoulder")],
        fields: vec![
            Field::cm("band", "Band Width at the Centre Back", 2.0, 0.8, 5.0),
            Field::cm("deep", "Pleat Width at the Centre Back", 18.0, 8.0, 30.0),
            Field::cm("seam", "Back Seam below the Band", 5.0, 2.0, 15.0),
            Field::cm("up", "Back Seam above the Armhole Notch", 7.0, 1.0, 15.0),
            Field::cm("dart", "Dart between Band and Pleat", 1.0, 0.0, 3.0),
            Field::cm("below", "Front Dart below the Neck", 2.0, 0.5, 20.0),
        ],
    }
}

/// The back with the dart of its shoulder blade turned into the neck, on its own common drawing.
struct Back<'a> {
    t: Torso<'a>,
    flat: Flat,
    tip: Point,
    /// Neck to shoulder, shoulder to armhole, armhole to side, and from the hem up the centre.
    places: [f64; 5],
    /// How far from the neck the dart is on the shoulder.
    dart: f64,
}

impl<'a> Back<'a> {
    fn of(w: &Work<'a>) -> Res<Self> {
        let (t, _) = w.taken(1).ok_or(NO_ROOM)?;
        let t = Torso::at_page(w, t)?;
        let shoulder = t.darts(Role::Shoulder);
        let dart = shoulder.iter().max_by(|a, b| a.angle.total_cmp(&b.angle)).ok_or("The back needs an open dart in the shoulder")?;
        if open_darts(&t.line).iter().filter(|d| d.tip.distance(dart.tip) < 1e-3).count() != 1 {
            return Err("The back needs an open dart in the shoulder".into());
        }
        let cone = Cone::of(&t.line, dart.tip).map_err(said)?;
        let places = [Role::Shoulder, Role::Armhole, Role::Side, Role::Hem, Role::Centre].map(|r| cone.place(t.begin(r)));
        let [s, _, _, hem, _] = places;
        if s < TURNED + 1.0 {
            return Err("The neck of the back is too narrow".into());
        }
        let flat = cone.open(s - TURNED, hem + 0.1).ok_or(NO_ROOM)?;
        let on = cone.darts().first().map(|d| d.0).ok_or(NO_ROOM)?;
        let tip = dart.tip;
        Ok(Self { t, flat, tip, places, dart: on - s })
    }

    fn arc(&self, from: f64, to: f64) -> Res<Line> {
        self.flat.arc(from, to).ok_or_else(|| NO_ROOM.into())
    }

    /// Turns the part at the centre about the end of the dart, to close it by this share.
    fn closing(&self, share: f64) -> Affine {
        Affine::rotate_about(self.flat.angle * share, self.tip)
    }
}

/// How the back lies on the front, and where the pleat runs.
struct Laid {
    /// From the back to the pleated piece: its outer part, and the part at the centre.
    outer: Affine,
    middle: Affine,
    /// About the notch.
    turn: Affine,
    /// The upper end of the pleat at the centre back.
    top: Point,
}

struct Band {
    /// The neck of the back and the edge at its centre, from the shoulder on, and the seam to the point on the shoulder.
    edge: Line,
    seam: Line,
}

/// The strip along the neck of the back, laid on the shoulder of the front.
fn band(w: &Work<'_>, k: &Back<'_>, [neck, on, notch]: [Point; 3]) -> Res<Band> {
    let own = [Role::Neck, Role::Shoulder, Role::Centre].map(|r| k.t.run(r));
    let [hole, shoulder, centre] = &own;
    let lay = laid_on([start(shoulder), start(shoulder) + leaves(shoulder)], [neck, on]);
    let wide = w.get("band");
    let whole = long(centre);
    let edge = chain(&[&backwards(hole), &backwards(&part(centre, whole - wide, whole).ok_or(NO_ROOM)?)]).turned(lay);
    let first = end(&edge);
    let along = lay * (start(hole) + leaves(hole)) - lay * start(hole);
    Ok(Band { edge, seam: curve(first, along, on, (notch - on).normalize()) })
}

/// Turns a back over and lays the line `from` of it on the line `to`, with their first points together.
fn laid_on(from: [Point; 2], to: [Point; 2]) -> Affine {
    let [a, b] = from.map(|p| OVER * p);
    let [p, q] = to;
    Affine::translate(p.to_vec2()) * Affine::rotate((q - p).atan2() - (b - a).atan2()) * Affine::translate(-a.to_vec2()) * OVER
}

/// Turn the back about the notch until its centre, made longer, runs through `third`, with the pleat as wide as
/// asked for. The dart of the shoulder blade closes for that, as far as it can.
fn turned(k: &Back<'_>, lay: Affine, [low, high]: [Point; 2], (notch, third, deep): (Point, Point, f64)) -> Option<(Affine, f64, f64)> {
    let w = third - notch;
    let at = |share: f64| {
        let m = lay * k.closing(share);
        let (n, up) = (m * high - notch, (m * high - m * low).normalize());
        let off = up.cross(n);
        let along = (w.hypot2() - off * off).max(0.0).sqrt();
        let fits = off.abs() < w.hypot();
        fits.then(|| (w.atan2() - off.atan2(along) - up.atan2(), along - up.dot(n)))
    };
    let share = solve(|s| Some(at(s)?.1 - deep), 0.5, 0.05, [0.0, 1.0]).or_else(|| {
        let miss = |s: &f64| at(*s).map_or(f64::INFINITY, |x| (x.1 - deep).abs());
        [0.0, 1.0].into_iter().min_by(|a, b| miss(a).total_cmp(&miss(b)))
    })?;
    let (angle, wide) = at(share)?;
    Some((Affine::rotate_about(angle, notch), share, wide))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let k = Back::of(w)?;
    if b.t.base.index == k.t.base.index {
        return Err("Front and back must be two pieces".into());
    }
    let ([s0, s1], [c0, c1]) = (b.role(Role::Shoulder), b.role(Role::Centre));
    let open = c1 - w.get("below");
    if open < c0 + 3.0 {
        return Err("The centre front is too short for the dart".into());
    }
    let o = b.open(open, 0.5 * (b.role(Role::Side)[0] + c0))?;
    if k.dart > s1 - s0 - 2.0 || k.dart < 0.8 {
        return Err("The dart in the back shoulder has to lie farther from both ends of the shoulder".into());
    }
    let notch_at = b.notch();
    let [neck, on, notch] = [o.point(s0)?, o.point(s0 + k.dart)?, o.point(notch_at)?];
    let band = band(w, &k, [neck, on, notch])?;

    // Where the back lies when it is sewn to the front at the shoulder.
    let [bs, ba, bh, _, bc] = k.places;
    let shoulder = k.arc(bs, ba)?;
    let lay = laid_on([start(&shoulder), end(&shoulder)], [neck, o.point(s1)?]);
    let whole = k.flat.whole;
    let high = k.flat.at(whole - w.get("band")).ok_or(NO_ROOM)?;
    let from = whole - w.get("band") - w.get("seam");
    if from < bc + 3.0 {
        return Err("The back seam lies below the hem. Set it higher".into());
    }
    let low = k.flat.at(from).ok_or(NO_ROOM)?;
    let (seam, side) = seam(w, &k, [low, high], [ba, bh])?;

    // The other side of the small dart has to be as long as the band.
    let want = long(&band.seam);
    let up = (on - notch).normalize();
    let mut more = want;
    let mut found = None;
    for _ in 0..40 {
        let third = on + up * more;
        let (turn, share, wide) =
            turned(&k, lay, [low, high], (notch, third, w.get("deep"))).ok_or("The back is too short to be laid round the neck like this")?;
        let middle = turn * lay * k.closing(share);
        let top = third + (middle * high - third).normalize() * w.get("dart");
        let off = want - top.distance(on);
        found = Some((Laid { outer: turn * lay, middle, turn, top }, wide));
        if off.abs() < 1e-9 {
            break;
        }
        more += off;
    }
    let (l, wide) = found.ok_or(NO_ROOM)?;
    if wide < w.get("dart") + 2.0 || (l.middle * high - l.top).dot(l.middle * low - l.top) < 0.0 {
        return Err("The back leaves no room for the pleat".into());
    }
    let one = joined(&b, &o, &k, &Seams { band: &band, seam: &seam, laid: &l, points: [on, notch, low, high], places: [s0, notch_at, side] })?;
    let two = lower(&k, &seam, [side, from])?;
    let mut out = Outcome::default();
    out.say("Width of the pleat at the centre back", wide, Unit::Cm);
    out.say("Seam of the band", want, Unit::Cm);
    out.say("Edge of the pleat that is sewn to it", l.top.distance(on), Unit::Cm);
    out.say("Seam across the back, on both parts", long(&seam[0]) + long(&seam[1]), Unit::Cm);
    out.say("Shoulder of the front", s1 - s0, Unit::Cm);
    out.say("Shoulder of the back without its dart", ba - bs, Unit::Cm);
    if (wide - w.get("deep")).abs() > 0.05 {
        out.notes.push("This back does not allow the width that you asked for: the pleat got the nearest one");
    }
    out.parts = vec![one, two];
    out.notes.push("Sew the band to the edge of the pleat, then lay the fold down over it. The band has a seam at the centre back");
    noted(&mut out, &b);
    Ok(out)
}

/// The seam across the back: from the centre to the end of the dart, and on to the armhole; and where that is.
fn seam(w: &Work<'_>, k: &Back<'_>, [low, high]: [Point; 2], [ba, bh]: [f64; 2]) -> Res<([Line; 2], f64)> {
    let side = notch_on(&k.t, [ba, bh], &|p| k.flat.at + crate::lay_on::run::far_along(&k.flat.edge, p)) - w.get("up");
    if side < ba + 1.0 {
        return Err("The back seam lies above the shoulder. Set it lower at the armhole".into());
    }
    let last = k.flat.at(side).ok_or(NO_ROOM)?;
    let across = right(high - low).normalize();
    if (k.tip - low).dot(across) < 1.0 || (last - k.tip).dot(across) < 1.0 {
        return Err("The dart of the back has to end between the centre and the armhole".into());
    }
    let way = (last - low).normalize();
    Ok(([curve(low, across, k.tip, way), arc(k.tip, way, last)], side))
}

struct Seams<'a> {
    band: &'a Band,
    seam: &'a [Line; 2],
    laid: &'a Laid,
    /// On the shoulder, at the notch, and on the centre back: at the seam and at the band.
    points: [Point; 4],
    places: [f64; 3],
}

/// The front with the band, the pleat and the upper back.
fn joined(b: &Bust<'_>, o: &Open<'_>, k: &Back<'_>, s: &Seams<'_>) -> Res<Part> {
    let (l, [on, notch, low, high], [s0, notch_at, side]) = (s.laid, s.points, s.places);
    let [bs, ba, ..] = k.places;
    let ([lead, tail], c1) = (o.mouth(), b.role(Role::Centre)[1]);
    let still = Affine::IDENTITY;
    let [middle, outer] = s.seam;
    let mut bits = vec![Bit::new(straight(lead, b.tip), Join::On), Bit::new(straight(b.tip, tail), Join::On)];
    bits.extend(o.bits(o.at, c1, still, Join::On)?);
    bits.extend(o.bits(0.0, s0, still, Join::On)?);
    bits.push(Bit::new(s.band.edge.clone(), Join::On));
    bits.push(Bit::new(s.band.seam.clone(), Join::On));
    bits.push(Bit::new(straight(on, l.top), Join::On));
    bits.push(Bit::new(straight(l.top, l.middle * low), Join::On));
    bits.push(Bit::new(middle.turned(l.middle), Join::Kept));
    bits.push(Bit::new(outer.turned(l.outer), Join::On));
    let hole = k.arc(ba, side)?;
    bits.push(Bit::new(backwards(&hole).turned(l.outer), Join::Kept));
    bits.extend(o.bits(b.role(Role::Armhole)[0], notch_at, l.turn, Join::On)?);
    bits.extend(o.bits(notch_at, o.at, still, Join::On)?);
    let new = outline(&bits, REACH);

    let cut = straight(on, notch);
    let place = s0 + k.dart;
    let mut moves: Moves = o.flat.refined(&region(&[&o.arc(place, notch_at)?, &backwards(&cut)]), l.turn);
    moves.extend(o.flat.refined(&region(&[&o.arc(notch_at, o.at)?, &dot(b.tip), &o.arc(o.at, c1)?, &o.arc(0.0, place)?, &cut]), still));
    let mut one = b.part("Vorderteil mit Falte", &new, &moves);
    // What is drawn on the upper back comes along.
    let page = b.t.to.inverse();
    let upper = [
        (region(&[&k.arc(k.places[4], k.flat.at)?, &dot(k.tip), &backwards(middle)]), l.middle),
        (region(&[&k.arc(bs, side)?, &backwards(outer)]), l.outer),
    ];
    let own = k.t.base.inner(&k.t.base.piece.outline);
    for (r, m) in upper.iter().flat_map(|(r, m)| k.flat.refined(r, *m)) {
        let line = |i: &crate::book::Inner| on_cloth(&i.line.turned(k.t.to), &r);
        one.lines.extend(own.iter().flat_map(line).map(|x| kept(x.turned(page * m))));
    }
    let inside = l.middle * high;
    let fold = l.top.midpoint(inside);
    let draw = |x: &Line, name: &'static str, look: Look| Drawn { line: b.on_page(x), name, look };
    one.lines.push(draw(&straight(fold, notch), "Faltenbruch", Look::Fold));
    let laid = l.turn * on;
    one.lines.push(draw(
        &chain(&[&curve(inside, right(l.middle * high - l.middle * low) * -1.0, laid, (notch - laid).normalize()), &straight(laid, notch)]),
        "Anlegelinie",
        Look::Help,
    ));
    one.notches.extend([on, notch].map(|p| b.point_on_page(p)));
    one.fold = true;
    one.count = 1;
    Ok(one)
}

fn lower(k: &Back<'_>, seam: &[Line; 2], [side, from]: [f64; 2]) -> Res<Part> {
    let [middle, outer] = seam;
    let mut bits = vec![Bit::new(middle.clone(), Join::On), Bit::new(outer.clone(), Join::On)];
    let hem = k.arc(side, from)?;
    bits.push(Bit::new(hem, Join::On));
    let line = k.t.page(&outline(&bits, REACH));
    let lines: Vec<Drawn> = k.t.base.lines_on(&line);
    let mut two = k.t.base.part("Rückenteil unten", line, lines, &crate::book::darts::shared::stays);
    let page = k.t.to.inverse();
    two.grain = Some((crate::book::clicks::within(&two.outline), page * Point::new(0.0, 1.0) - page * Point::ZERO));
    two.fold = true;
    two.count = 1;
    Ok(two)
}
