//! A yoke that swings from the centre through the bust point up toward the shoulder, with the darts gathered
//! into its level end.

use kurbo::{Affine, Point, Vec2};

use super::bust::Bust;
use super::cuts::{Course, Widths, plain, wide};
use super::gather::{GATHER_FROM, GATHER_TO, noted};
use super::{BUST, FRONT};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, end, hit, long, straight};
use crate::shape::{Line, Node};

pub fn kind() -> Kind {
    Kind {
        key: "roundYoke",
        label: "Rounded Yoke through the Bust",
        chapter: BUST,
        about: "Cuts off a yoke that swings through the bust point up toward the shoulder, and gathers the darts into its level end.",
        asks: vec![Ask::one(Pick::Piece, FRONT)],
        fields: vec![
            Field::cm("deep", "Yoke Depth at the Centre", 21.0, 5.0, 60.0),
            Field::cm("beside", "Corner beside the Neck by", 5.0, 0.5, 20.0),
            Field::cm("below", "Corner below the Shoulder by", 10.0, 1.0, 40.0),
            Field::count("cuts", "Number of Cuts", 2.0, 0.0, 8.0),
        ],
    }
}

/// From the centre level through the bust point and up to the corner.
fn swung(a: Point, tip: Point, c: Point) -> Line {
    let (one, two) = (tip - a, c - tip);
    let way = (one.normalize() + two.normalize()).normalize();
    let (r, s) = (0.38 * one.hypot(), 0.38 * two.hypot());
    let nodes = vec![
        Node::new(a, a, a + Vec2::new(r, 0.0)),
        Node { smooth: true, ..Node::new(tip, tip - way * r, tip + way * s) },
        Node::new(c, c + Vec2::new(0.0, s), c),
    ];
    Line { nodes, closed: false }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let [c0, c1] = b.role(Role::Centre);
    let o = b.open(b.hem_dart()?, c0 + 0.1)?;
    let ([s0, s1], [a0, a1]) = (b.role(Role::Shoulder), b.role(Role::Armhole));
    if w.get("beside") > s1 - s0 - 1.0 {
        return Err("The shoulder is shorter than that: set the corner nearer to the neck".into());
    }
    let corner = o.point(s0 + w.get("beside"))? + Vec2::new(0.0, w.get("below"));
    let centre = o.arc(c0, c1)?;
    let deep = w.get("deep");
    if deep > long(&centre) - 1.0 {
        return Err("The yoke is longer than the centre".into());
    }
    let from = c1 - deep;
    let begin = o.point(from)?;
    if begin.y < b.tip.y + 1.0 {
        return Err("The yoke has to begin below the bust point. Make it deeper at the centre".into());
    }
    if corner.y > b.tip.y - 2.0 || corner.x < b.tip.x || begin.x > b.tip.x - 2.0 {
        return Err("The corner has to lie above the bust point and not nearer to the centre than it".into());
    }
    let hole = o.arc(a0, a1)?;
    let cm = hit(&hole, corner, Vec2::new(1.0, 0.0)).ok_or("The corner does not lie beside the armhole. Change its height")?;
    let last = at(&hole, cm).ok_or(NO_ROOM)?;
    let level = last.x - corner.x;
    if level < 1.5 {
        return Err("The level end of the yoke is too short for the gathers".into());
    }
    let round = swung(begin, b.tip, corner);
    let line = chain(&[&round, &straight(corner, last)]);
    let (turn, n) = (long(&round), w.count("cuts") + 1);
    let spots = (0..n).map(|k| (turn + level * k as f64 / n as f64, 1.0 / n as f64)).collect();
    let widths = Widths { at: spots, extra: None, notches: [turn, turn + level] };
    let course = Course { line: &line, from, to: a0 + cm };
    let (upper, moves) = plain(&o, &course, Affine::IDENTITY)?;
    let made = wide(&o, &course, &widths, true)?;
    let mut yoke = b.part("Passe vorne", &upper, &moves);
    let mut lower = b.part("Vorderteil unten", &made.outline, &made.moves);
    let half = at(&round, 0.5 * turn).ok_or(NO_ROOM)?;
    yoke.notches.push(b.point_on_page(half));
    lower.notches.push(b.point_on_page(made.ends[0] * half));
    let mut out = Outcome::default();
    out.say("Rounded seam, on both parts", turn, Unit::Cm);
    out.say(GATHER_TO, end(&line).x - corner.x, Unit::Cm);
    out.say(GATHER_FROM, long(&made.wide), Unit::Cm);
    out.parts = vec![yoke, lower];
    out.notes.push("Gather the top of the lower part, from the corner to the armhole, to the length above");
    noted(&mut out, &b);
    Ok(out)
}
