//! Backs that are open: a slit between halves that meet at the neck, halves that end in an arc, and halves that
//! lie across each other. Below the last two lies a whole back.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::cloth::{FACING, OTHER_PIECE, drawn, facing, no_room, part, strip};
use crate::book::darts::shared::Res;
use crate::book::details::draw::kind;
use crate::book::shape::torso::{Role, Torso, level};
use crate::book::{Ask, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{arrives, bow_to, chain, close, curve, cut, end, far_along, long, solve, start, straight};
use crate::shape::{Line, SAME, backwards};
use crate::split::crossings;

const FORMS: &[(&str, &str)] =
    &[("slit", "Slit between the Shoulder Blades"), ("arc", "Halves End in an Arc"), ("crossed", "Halves Cross Each Other")];
const CENTRE: &str = "Hintere Mitte";
const NECK_SHORT: &str = "The neck of the back is shorter than that";
const HEM_SHORT: &str = "The hem of the back is shorter than that";
const SHOULDER_SHORT: &str = "The shoulder is shorter than that";
/// A waist nearer to the hem than this is the hem (cm).
const LOW: f64 = 3.0;
/// The facing of a slit goes on below its end by this much more than it is wide (cm).
const BELOW: f64 = 0.5;

pub fn kind_of() -> Kind {
    kind(
        ("openBack", "Open Back"),
        super::BACKS,
        "The back shows an opening: a slit below the neck, two halves that end in an arc, or two halves that cross each other.",
        vec![Ask::one(Pick::Seam, "Centre seam of the back"), Ask::maybe(Pick::Edge, "Waist at the side seam")],
        vec![
            Field::choice("form", "Shape", FORMS),
            Field::cm("past", "Halves Lie over the Centre at the Neck by", 3.0, 0.5, 7.0).with("form", 0),
            Field::cm("ends", "Slit Ends above the Waist by", 4.5, 0.0, 25.0).with("form", 0),
            Field::cm("hollow", "Slit Is Hollow by", 1.5, 0.0, 6.0).with("form", 0),
            Field::cm("neckOff", "From the Centre at the Neck", 6.0, 0.5, 15.0).with("form", 1),
            Field::cm("hemOff", "From the Centre at the Hem", 8.5, 0.5, 30.0).with("form", 1),
            Field::cm("arcOff", "Arc Bows Out by", 1.5, 0.0, 8.0).with("form", 1),
            Field::cm("onShoulder", "Runs along the Other Shoulder by", 3.0, 0.5, 12.0).with("form", 2),
            Field::cm("waistLeft", "Width Left at the Waist", 8.3, 2.0, 30.0).with("form", 2),
            Field::cm("hemLeft", "Width Left at the Hem", 8.0, 2.0, 40.0).with("form", 2),
            facing(2.0).starting("form", &[2.0, 3.0, 0.0]),
            Field::tick("under", "Whole Back below It", true).with("form", Field::NOT_FIRST),
        ],
    )
}

/// Mirrored at the centre of the common drawing.
fn over() -> Affine {
    Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
}

fn waist(w: &Work<'_>, t: &Torso<'_>) -> Res<Point> {
    let clicked = w.taken(1).map(|(c, _)| c);
    if clicked.is_some_and(|c| c.piece != t.base.index) {
        return Err(OTHER_PIECE.into());
    }
    t.waist(clicked.map(|c| c.at))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let t = Torso::of(w, 0, Some(Role::Centre))?;
    match w.count("form") {
        0 => slit(w, &t),
        1 => halves(w, &t, arc(w, &t)?),
        _ => halves(w, &t, crossed(w, &t)?),
    }
}

/// The upper halves: their outline, the open edge from the top down, and what the facing begins and ends on.
struct Open {
    outline: Line,
    edge: Line,
    top: Line,
    low: Line,
    /// The outline lies on the piece and on the piece mirrored at the centre.
    both: bool,
}

fn arc(w: &Work<'_>, t: &Torso<'_>) -> Res<Open> {
    let (neck, hem) = (t.run(Role::Neck), t.run(Role::Hem));
    let [_, neck] = cut(&neck, w.get("neckOff")).filter(|[_, l]| long(l) > 0.5).ok_or(NECK_SHORT)?;
    let [hem, _] = cut(&hem, long(&hem) - w.get("hemOff")).filter(|[l, _]| long(l) > 1.0).ok_or(HEM_SHORT)?;
    let (a, b) = (start(&neck), end(&hem));
    // It comes to the hem square, so that the hem runs on.
    let v = arrives(&hem);
    let edge = bow_to(a, b, Vec2::new(v.y, -v.x), -w.get("arcOff"));
    let rest = [t.run(Role::Shoulder), t.run(Role::Armhole), t.run(Role::Side)];
    let outline = close(&[&neck, &rest[0], &rest[1], &rest[2], &hem, &backwards(&edge)]);
    Ok(Open { outline, edge, top: chain(&[&neck, &rest[0]]), low: backwards(&hem), both: false })
}

fn crossed(w: &Work<'_>, t: &Torso<'_>) -> Res<Open> {
    let (neck, shoulder, side, hem) = (t.run(Role::Neck), t.run(Role::Shoulder), t.run(Role::Side), t.run(Role::Hem));
    let [there, _] = cut(&shoulder, w.get("onShoulder")).filter(|[_, l]| long(l) > 0.5).ok_or(SHOULDER_SHORT)?;
    let [hem, _] = cut(&hem, w.get("hemLeft")).filter(|[_, l]| long(l) > 0.5).ok_or(HEM_SHORT)?;
    let waist = waist(w, t)?;
    let across = chain(&[&neck, &there]).turned(over());
    let (a, b) = (end(&across), end(&hem));
    let v = arrives(&hem);
    let down = Vec2::new(v.y, -v.x);
    let edge = if end(&side).y - waist.y < LOW {
        let chord = (b - a).normalize();
        curve(a, chord - 0.4 * (down - chord), b, down)
    } else {
        let p = waist - Vec2::new(w.get("waistLeft"), 0.0);
        let (upper, lower) = ((p - a).normalize(), (b - p).normalize());
        // At the waist it has turned most of the way down.
        let there = (0.3 * upper + 0.7 * lower).normalize();
        chain(&[&curve(a, upper - 0.35 * (there - upper), p, there), &curve(p, there, b, down)])
    };
    let rest = [t.run(Role::Armhole), side];
    let back = backwards(&across);
    let outline = close(&[&back, &neck, &shoulder, &rest[0], &rest[1], &hem, &backwards(&edge)]);
    Ok(Open { outline, edge, top: chain(&[&back, &neck]), low: backwards(&hem), both: true })
}

fn halves(w: &Work<'_>, t: &Torso<'_>, o: Open) -> Res<Outcome> {
    let mut out = Outcome::default();
    let moves = if o.both { vec![Affine::IDENTITY, over()] } else { vec![Affine::IDENTITY] };
    let mut lines = vec![];
    let mut notches = vec![];
    if o.both {
        let plumb = straight(Point::new(0.0, -50.0), Point::new(0.0, end(&o.edge).y + 50.0));
        let across = crossings(&o.edge, &plumb).into_iter().next().ok_or_else(no_room)?;
        lines.push(drawn(straight(start(&t.run(Role::Neck)), across), CENTRE, Look::Help));
        notches.push(across);
        out.say("The halves cross below the neck by", across.y - start(&t.run(Role::Neck)).y, Unit::Cm);
    }
    let mut upper = part(t, "Rückenteil oben", &o.outline, lines, &moves);
    upper.count = 2;
    upper.notches.extend(notches.iter().map(|p| t.to.inverse() * *p));
    if !o.both {
        upper.lines.extend(t.base.lines_on(&upper.outline));
    }
    out.parts.push(upper);
    let wide = w.get("facing");
    if wide > SAME {
        // The edge runs down and the cloth lies out from the centre.
        let (line, _) = strip(&o.edge, wide, &o.top, Some(&o.low))?;
        let mut p = part(t, FACING, &line, vec![], &moves);
        p.count = 2;
        out.parts.push(p);
    } else {
        out.notes.push("Without a facing cut the open halves twice more as their lining, and turn the edge");
    }
    if w.on("under") {
        out.parts.push(whole(t));
        out.notes.push("The whole back lies below: sew both layers together at the neck, the shoulders, the armholes and the sides");
    }
    out.say("Open edge", long(&o.edge), Unit::Cm);
    out.say("Side seam", t.bare(Role::Side), Unit::Cm);
    out.say("Shoulder", t.bare(Role::Shoulder), Unit::Cm);
    Ok(out)
}

/// The back in one, its centre straight and on the fold.
fn whole(t: &Torso<'_>) -> Part {
    let hem = t.run(Role::Hem);
    let (a, b) = (start(&t.run(Role::Neck)), end(&hem));
    let foot = Point::new(a.x, b.y);
    // Cloth is only added: a hem that reaches beyond the straight centre stays.
    let hem = if b.x > a.x + 0.01 { chain(&[&hem, &straight(b, foot)]) } else { hem };
    let fold = straight(end(&hem), a);
    let runs = [Role::Neck, Role::Shoulder, Role::Armhole, Role::Side].map(|r| t.run(r));
    let line = close(&[&runs[0], &runs[1], &runs[2], &runs[3], &hem, &fold]);
    let mut p = part(t, "Rückenteil unten", &line, vec![], &[Affine::IDENTITY]);
    p.lines = t.base.lines_on(&p.outline);
    p.lines.push(drawn(fold.turned(t.to.inverse()), "Bruch", Look::Fold));
    p.fold = true;
    p
}

fn slit(w: &Work<'_>, t: &Torso<'_>) -> Res<Outcome> {
    let (neck, centre, hem) = (t.run(Role::Neck), t.run(Role::Centre), t.run(Role::Hem));
    let low = waist(w, t)?.y - w.get("ends");
    let z = level(&centre, low)
        .filter(|p| p.y < end(&hem).y - 1e-6 || w.get("ends") > 0.0)
        .ok_or("The slit ends below the piece: click the waist higher up")?;
    if low < start(&neck).y + 4.0 {
        return Err("There is no room for the slit between the neck and its end".into());
    }
    let [rest, _] = cut(&centre, far_along(&centre, z)).ok_or(NO_ROOM)?;
    let [there, _] = cut(&neck, w.get("past")).filter(|[_, l]| long(l) > 0.5).ok_or(NECK_SHORT)?;
    let across = backwards(&there.turned(over()));
    let a = start(&across);
    let into = -arrives(&rest);
    // How far the edge goes in beside the centre at most.
    let deepest = |l: &Line| {
        let all = l.iter_segments().flat_map(|s| (1..40).map(move |k| s.eval(f64::from(k) / 40.0)));
        all.filter_map(|p| level(&centre, p.y).map(|c| p.x - c.x)).fold(f64::NEG_INFINITY, f64::max)
    };
    let hollow = w.get("hollow");
    let bow = if hollow > 0.0 {
        solve(|b| Some(deepest(&bow_to(a, z, into, -b)) - hollow), hollow + 1.5, 0.5, [0.0, 14.0]).ok_or_else(no_room)?
    } else {
        0.0
    };
    let edge = bow_to(a, z, into, -bow);
    let runs = [Role::Shoulder, Role::Armhole, Role::Side].map(|r| t.run(r));
    let outline = close(&[&across, &neck, &runs[0], &runs[1], &runs[2], &hem, &rest, &backwards(&edge)]);
    let page = t.to.inverse();
    let mut change = t.change(&outline);
    let mine = cut(&centre, far_along(&centre, z)).map(|[_, l]| l).ok_or(NO_ROOM)?;
    let on = crate::book::darts::shared::on_cloth(&mine, &outline);
    change.lines.extend(on.into_iter().map(|l| drawn(l.turned(page), CENTRE, Look::Help)));
    change.notches = vec![page * end(&there), page * z];
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    let wide = w.get("facing");
    if wide > SAME {
        let seam = backwards(&rest);
        let more = (wide + BELOW).min(long(&seam));
        let long_edge = chain(&[&edge, &cut(&seam, more).ok_or(NO_ROOM)?[0]]);
        let (line, _) = strip(&long_edge, wide, &chain(&[&across, &neck]), None)?;
        let mut p = part(t, FACING, &line, vec![], &[Affine::IDENTITY, over()]);
        p.count = 2;
        p.notches.push(page * z);
        out.parts.push(p);
    }
    out.say("Edge of the slit", long(&edge), Unit::Cm);
    out.say("Slit from the neck to its end", z.y - start(&neck).y, Unit::Cm);
    out.say("Centre seam below the slit", long(&rest), Unit::Cm);
    out.say("Neck of the back, half before", long(&neck), Unit::Cm);
    out.say("Neck of the back, half after", long(&neck) + long(&across), Unit::Cm);
    out.notes.push("At the neck each half ends at the notch of the other one; close them there with a button or a hook");
    Ok(out)
}
