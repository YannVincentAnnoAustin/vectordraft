//! A skirt whose back has its seam beside the centre, with one deep pleat cut on, and a hem that falls to it.

use kurbo::{Affine, Point, Vec2};

use super::cloth::{drawn, facing, from_base, no_room, strip, way};
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res};
use crate::book::details::draw::kind;
use crate::book::{Ask, Field, Kind, Look, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, close, end, far_along, leaves, long, part, start, straight};
use crate::measure::{place_on, seams};
use crate::shape::{Line, Node, SAME, backwards};
use crate::skirts::{Half, Read, read};
use crate::split::crossings;

const WHOLE: &str = "Click the straight centre of half a back skirt with a waist, a side seam and a hem";
const TIGHT: &str = "The hem would not lie below the pleat and the skirt: change its height";

pub fn kind_of() -> Kind {
    kind(
        ("slantSkirt", "Slanted Back Skirt with a Large Pleat"),
        super::PEPLUMS,
        "Both backs of a skirt with their seam beside the centre, a large pleat cut on below it and a hem that falls from the side to the pleat.",
        vec![Ask::one(Pick::Seam, "Centre back of the skirt")],
        vec![
            Field::cm("offCentre", "Seam beside the Centre by", 7.0, 0.0, 20.0),
            Field::cm("pleatFrom", "Pleat Begins below the Waist at", 40.0, 5.0, 90.0),
            Field::cm("pleatWide", "Width of the Pleat on Each Back", 32.0, 3.0, 60.0),
            Field::cm("hemDrop", "Hem at the Pleat Lower than at the Side by", 22.0, 0.0, 60.0),
            Field::cm("seamEnd", "Seam Sewn On into the Pleat by", 5.0, 0.0, 30.0),
            facing(4.0),
            Field::tick("swapSeam", "The Seam Lies to the Right of the Centre", false),
        ],
    )
}

fn skirt<'a>(w: &Work<'a>) -> Res<(Base<'a>, Read)> {
    let (t, given) = w.taken(0).ok_or_else(no_room)?;
    let base = Base::new(w, t.piece, &[])?;
    let seam = seam_of(t, given).ok_or(WHOLE)?;
    let on = place_on(&given.piece.outline, &seam, 0.5 * seam.length);
    let up = given.up.unwrap_or(Vec2::new(0.0, -1.0));
    let fits = |r: &Read| {
        let near = r.half.centre.nearest(r.to.inverse() * on).is_some_and(|n| n.distance < 1e-3);
        near && !r.beyond && way(r.to, Vec2::new(0.0, -1.0)).dot(up) > 0.0
    };
    let read = (0..seams(&base.piece.outline).len()).filter_map(|s| read(&base.piece, s).ok()).find(fits).ok_or(WHOLE)?;
    Ok((base, read))
}

/// One of the two backs in the frame of the skirt, its centre at 0 and the side on the right.
struct Back {
    outline: Line,
    hem: Line,
    pleat: [Point; 2],
    seam: Point,
}

/// How far the hem runs on level beside the side seam and beside the pleat, as shares of its width: on the
/// back that is wider than half, and on the other one.
const LEVEL: [[f64; 2]; 2] = [[0.45, 0.25], [0.15, 0.7]];

/// The back whose seam lies `x` beside the centre.
fn back(w: &Work<'_>, half: &Half, x: f64) -> Res<Back> {
    let first = half.waist.first().ok_or(WHOLE)?;
    let top = start(first);
    let waist = if x <= SAME {
        chain(&[&straight(Point::new(x, top.y), top), first])
    } else {
        let ray = Line::polyline([(x, top.y - 50.0), (x, top.y + 50.0)]);
        let p = crossings(first, &ray).into_iter().next().ok_or("A dart lies between the seam and the centre: move the seam nearer to the centre")?;
        part(first, far_along(first, p), long(first)).ok_or_else(no_room)?
    };
    let seam = start(&waist);
    let deep = top.y + w.get("pleatFrom");
    let side = &half.side;
    let low = end(side);
    let corner = Point::new(x - w.get("pleatWide"), low.y + w.get("hemDrop"));
    if corner.y < deep + 2.0 {
        return Err(TIGHT.into());
    }
    let [near, far] = if x <= SAME { LEVEL[0] } else { LEVEL[1] };
    let wide = low.x - corner.x;
    let hem = Line {
        nodes: vec![Node::new(low, low, low + leaves(&half.hem) * (near * wide)), Node::new(corner, corner + Vec2::new(far * wide, 0.0), corner)],
        closed: false,
    };
    let pleat = [Point::new(x, deep), Point::new(corner.x, deep)];
    let mut edges = vec![waist];
    for (legs, waist) in half.legs.iter().zip(half.waist.iter().skip(1)) {
        edges.extend([legs[0].clone(), legs[1].clone(), waist.clone()]);
    }
    let edge = Line::polyline([corner, pleat[1], pleat[0], seam]);
    edges.extend([side.clone(), hem.clone(), edge]);
    Ok(Back { outline: close(&edges.iter().collect::<Vec<_>>()), hem, pleat, seam })
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (base, of) = skirt(w)?;
    let half = &of.half;
    let off = w.get("offCentre");
    let turned = of.to.determinant() < 0.0;
    let mut out = Outcome::default();
    let swap = w.on("swapSeam");
    let mut hems = 0.0;
    for (wider, x) in [(true, -off), (false, off)] {
        let made = back(w, half, x)?;
        // Seen from outside: on the left back the side lies on the left.
        let left = wider != swap;
        let (name, under) = if left { ("Hinterrock links", "Saumbeleg links") } else { ("Hinterrock rechts", "Saumbeleg rechts") };
        let page = if turned == left { of.to } else { of.to * Affine::FLIP_X };
        let home = of.to * page.inverse();
        let down = way(page, Vec2::new(0.0, 1.0));
        let on = |a: Point, b: Point| part_below(&made.outline, a, b);
        let [fold, _] = made.pleat;
        let mut lines = vec![drawn(on(fold, fold + Vec2::new(0.0, 300.0)), "Faltenbruch", Look::Fold)];
        if wider && off > SAME {
            let top = half.top();
            lines.push(drawn(on(top, top + Vec2::new(0.0, 300.0)), "Hintere Mitte", Look::Plain));
        }
        let mark = fold + Vec2::new(0.0, w.get("seamEnd"));
        if mark.distance(fold) > SAME {
            if lines.first().is_some_and(|l| mark.y > end(&l.line).y - 1.0) {
                return Err("The seam would be sewn shut down to the hem: end it higher".into());
            }
            lines.push(drawn(straight(mark - Vec2::new(0.7, 0.0), mark + Vec2::new(0.7, 0.0)), "Nahtende", Look::Plain));
        }
        let lines = super::cloth::turned(lines, page);
        out.parts.push(from_base(&base, name, made.outline.turned(page), lines, &[home], down));
        let wide = w.get("facing");
        if wide > SAME {
            let edge = backwards(&made.hem);
            let up = straight(start(&edge), made.pleat[1]);
            let (strip, _) = strip(&edge, wide, &up, Some(&backwards(&half.side)))?;
            out.parts.push(from_base(&base, under, strip.turned(page), vec![], &[home], down));
        }
        let labels = if left {
            ["Seam above the pleat, left", "Outer edge of the pleat, left"]
        } else {
            ["Seam above the pleat, right", "Outer edge of the pleat, right"]
        };
        out.say(labels[0], made.seam.distance(fold), Unit::Cm);
        out.say(labels[1], made.pleat[1].distance(end(&made.hem)), Unit::Cm);
        hems += long(&made.hem);
    }
    out.say("Hem of both backs", hems, Unit::Cm);
    out.notes.push("Sew the backs together down to the mark, then the upper and outer edges of the pleat, and lay it to one side");
    out.notes.push("The front needs a hem that ends as high at the side seam");
    Ok(out)
}

/// The line from `a` towards `b` as far as the piece goes.
fn part_below(outline: &Line, a: Point, b: Point) -> Line {
    let ray = straight(a, b);
    let ends = crossings(&ray, outline).into_iter().map(|p| far_along(&ray, p)).filter(|cm| *cm > 0.5);
    let far = ends.min_by(f64::total_cmp).and_then(|cm| at(&ray, cm)).unwrap_or(b);
    straight(a, far)
}
