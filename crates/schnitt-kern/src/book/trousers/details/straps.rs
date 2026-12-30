//! Straps for dungarees that meet at the centre back, and the loop for a hammer.

use kurbo::{Affine, Point, Vec2};

use super::{Ask, BACK, BIBS, Drawn, Field, Kind, Look, NARROW, Outcome, Part, Pick, Res, Run, Work};
use super::{cm, drawn, fold, kind, leg, line, on_leg, said};
use crate::book::clicks::within;
use crate::book::details::draw::{button, frame, on_piece};
use crate::book::{Change, Given, Taken};
use crate::lay_on::run::between;
use crate::shape::Line;
use crate::trousers::run::unit;

const DOWN: Vec2 = Vec2::new(0.0, 1.0);

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        kind(
            BIBS,
            "backStraps",
            "Straps That Meet at the Back",
            "Straps run over the shoulders from the bib and end behind at a triangle on the centre back, or on a small bridge above the band.",
            vec![Ask::one(Pick::Seam, "Shoulder of the back"), Ask::one(Pick::Seam, "Shoulder of the front")],
            vec![
                Field::choice("ends", "Straps End at", &[("triangle", "A Triangle at the Centre Back"), ("bridge", "A Bridge Above the Band")]),
                Field::cm("below", "Middle of the Triangle Below the Neck", 13.0, 6.0, 30.0).with("ends", 0),
                Field::cm("half", "Half Its Width and Height", 5.0, 2.0, 10.0).with("ends", 0),
                Field::cm("strap", "Width of the Straps", 4.0, 1.5, 8.0).with("ends", 0),
                Field::cm("bibBelow", "Bib Below the Neck in Front", 14.0, 4.0, 30.0).with("ends", 0),
                Field::cm("bibOut", "Half the Upper Edge of the Bib", 14.0, 5.0, 20.0).with("ends", 0),
                Field::cm("more", "Longer in Front for the Buckle", 10.0, 0.0, 30.0).with("ends", 0),
                Field::cm("bridge", "Half the Width of the Bridge", 6.5, 3.0, 14.0).with("ends", 1),
                Field::cm("tall", "Height of the Bridge", 6.0, 2.0, 15.0).with("ends", 1),
                Field::cm("rise", "Higher at the Centre Back", 2.0, 0.0, 8.0).with("ends", 1),
                Field::cm("foot", "Width of the Strap at the Bridge", 3.5, 1.5, 8.0).with("ends", 1),
                Field::cm("fromNeck", "From the Neck to the Strap, in Front", 7.5, 1.0, 12.0).with("ends", 1),
                Field::cm("atTop", "Width of the Strap at the Shoulder", 5.0, 1.5, 9.0).with("ends", 1),
            ],
        ),
        kind(
            BIBS,
            "hammerLoop",
            "Loop for a Hammer",
            "A folded strap runs from the side seam of the back and bends up to the lower edge of the back pocket.",
            vec![BACK],
            vec![
                Field::cm("side", "At the Side Below the Waist", 28.0, 12.0, 50.0),
                Field::cm("wide", "Width of the Loop", 2.5, 1.0, 6.0),
                Field::cm("level", "Level Part at the Side", 5.0, 3.0, 12.0),
                Field::cm("pocket", "Lower Edge of the Pocket Below the Dart", 12.0, 4.0, 25.0),
                Field::cm("aside", "Beside the Middle of the Pocket", 5.0, 0.0, 9.0),
                Field::cm("ends", "Sewn Under at Both Ends", 1.0, 0.0, 3.0),
            ],
        ),
    ]
}

/// The upper part of a bodice in a frame of its own: the top of its centre is the origin, the centre runs down from there and the
/// armhole is on the right.
struct Bodice {
    home: Affine,
    /// Where the shoulder meets the neck, its direction from there, and how long it is with its dart closed.
    neck: Point,
    way: Vec2,
    long: f64,
    /// The lower end of the centre, and the direction of the lower edge from there.
    low: Point,
    level: Vec2,
    /// The lower end of the side.
    side: Point,
    outline: Line,
}

fn bodice(t: &Taken, given: &Given) -> Res<Bodice> {
    let bad = "Click the shoulder of a bodice, next to the neck";
    let line = &given.piece.outline;
    let all = crate::measure::seams(line);
    let n = all.len();
    if n < 5 || !line.closed {
        return Err(bad.into());
    }
    let at = |i: usize| line.nodes.get(i).map(|n| n.p).unwrap_or_default();
    // From the clicked seam to both sides, over a dart in the shoulder.
    let walk = |forward: bool| -> Option<(usize, f64)> {
        let step = |i: usize| if forward { (i + 1) % n } else { (i + n - 1) % n };
        let (mut i, mut long) = (t.seam, 0.0);
        for _ in 0..3 {
            let (a, b) = (step(i), step(step(i)));
            let (one, two, next) = (all.get(a)?, all.get(b)?, all.get(step(b))?);
            let mouth = if forward { at(one.from).distance(at(two.to)) } else { at(one.to).distance(at(two.from)) };
            if (one.length - two.length).abs() > 0.3 || mouth > 0.4 * one.length || mouth > 9.0 {
                break;
            }
            long += next.length;
            i = step(b);
        }
        Some((i, long))
    };
    let own = all.get(t.seam).ok_or(bad)?.length;
    let ((next, more), (last, less)) = (walk(true).ok_or(bad)?, walk(false).ok_or(bad)?);
    let (after, before) = ((next + 1) % n, (last + n - 1) % n);
    let of = |i: usize| all.get(i).map_or(f64::INFINITY, |s| s.length);
    // The neck is the shorter one of the two next to the shoulder.
    let forward = of(after) < of(before);
    let run = |i: usize| all.get(i).map(|s| Run::of(between(line, s.from, s.to), None)).ok_or(bad);
    let turned = |i: usize| run(i).map(|r| if forward { r } else { r.back() });
    let go = |i: usize, k: usize| if forward { (i + k) % n } else { (i + n - k % n) % n };
    let near = if forward { next } else { last };
    let (shoulder, neck, centre) = (turned(near)?, turned(go(near, 1))?, turned(go(near, 2))?);
    // The centre is all but straight and longer than the neck: next to any other seam comes a curve or a short edge.
    if centre.length() > 1.03 * centre.start().distance(centre.end()) || centre.length() < neck.length() {
        return Err(bad.into());
    }
    let (level, side) = (turned(go(near, 3))?, turned(go(near, 4))?);
    let o = centre.start();
    let down = unit(centre.end() - o);
    let mut right = Vec2::new(-down.y, down.x);
    if (neck.start() - o).dot(right) < 0.0 {
        right = -right;
    }
    let home = frame(o, right, down);
    let to = home.inverse();
    let turn = |v: Vec2| unit((to * v.to_point()).to_vec2() - (to * Point::ORIGIN).to_vec2());
    let made = Bodice {
        home,
        neck: to * shoulder.end(),
        way: turn(-shoulder.into_end()),
        long: own + more + less,
        low: to * centre.end(),
        level: turn(level.out()),
        side: to * side.start(),
        outline: line.clone(),
    };
    if made.way.x < 0.3 || made.neck.x < 1.0 || neck.length() > 25.0 { Err(bad.into()) } else { Ok(made) }
}

impl Bodice {
    /// The place on the shoulder above `x`.
    fn over(&self, x: f64) -> Point {
        self.neck + (x - self.neck.x) / self.way.x * self.way
    }

    fn drawn(&self, lines: Vec<Drawn>) -> Vec<Drawn> {
        lines.into_iter().map(|d| drawn(d.line.turned(self.home), d.name, d.look)).collect()
    }

    fn part(&self, name: &str, ring: Run, count: usize) -> Part {
        let mut p = Part::new(name, ring.line.turned(self.home));
        (p.count, p.grain) = (count, Some((within(&p.outline), self.home * Point::new(0.0, 1.0) - self.home * Point::ORIGIN)));
        p
    }
}

pub(super) fn back(w: &Work<'_>) -> Res<Outcome> {
    let (one, two) = (w.taken(0).ok_or(NARROW)?, w.taken(1).ok_or(NARROW)?);
    if one.0.piece == two.0.piece {
        return Err("Front and back must be two pieces".into());
    }
    let (behind, before) = (bodice(one.0, one.1)?, bodice(two.0, two.1)?);
    let pieces = [one.0.piece, two.0.piece];
    if w.count("ends") == 0 { triangle(w, &behind, &before, pieces) } else { bridge(w, &behind, &before, pieces) }
}

fn triangle(w: &Work<'_>, back: &Bodice, front: &Bodice, [back_piece, front_piece]: [usize; 2]) -> Res<Outcome> {
    let (below, half, wide) = (w.get("below"), w.get("half"), w.get("strap"));
    let (bib_low, bib_out, more) = (w.get("bibBelow"), w.get("bibOut"), w.get("more"));
    let inner = bib_out - wide;
    let far = |p: Point| (p - front.neck).dot(front.way);
    let (at_in, at_out) = (front.over(inner), front.over(bib_out));
    if far(at_in) < 0.3 || far(at_out) > front.long - 0.2 || far(at_out) > back.long - 0.2 {
        return Err("The strap must cross the shoulder: make the bib wider or narrower".into());
    }
    let end = bib_low - 1.0;
    if below < half + 1.0 {
        return Err("The triangle must lie below the neck".into());
    }
    // The front part of the strap laid on the shoulder of the back.
    let place = |p: Point| back.neck + far(p) * back.way;
    let (b_in, b_out) = (place(at_in), place(at_out));
    let flip = Affine::scale_non_uniform(1.0, -1.0);
    let turn = |v: Vec2| v.y.atan2(v.x);
    let flipped = (flip * front.way.to_point()).to_vec2();
    let lay = Affine::translate(b_in.to_vec2()) * Affine::rotate(turn(back.way) - turn(flipped)) * flip * Affine::translate(-at_in.to_vec2());
    let (low_in, low_out) = (lay * Point::new(inner, end + more), lay * Point::new(bib_out, end + more));
    let (top, corner, foot) = (Point::new(0.0, below - half), Point::new(half, below), Point::new(0.0, below + half));
    let along = unit(b_in - low_in);
    let shut = Run::straight([corner, top], None);
    // Both edges run into the triangle square to its edge.
    let across_edge = unit(Vec2::new(-1.0, 1.0));
    let edge_in = Run::bent(b_in, along, top, along + across_edge, None);
    let edge_out = Run::bent(corner, -(along + across_edge), b_out, -along, None);
    let ring = Run::ring([shut.clone(), Run::of(edge_in.back().line, None), Run::straight([b_in, low_in, low_out, b_out], None), edge_out.back()]);
    if crate::shape::crosses_itself(&ring.line) {
        return Err(NARROW.into());
    }
    let mut strap = back.part("Träger", ring, 4);
    strap.notches = [b_in, b_out].map(|p| back.home * p).to_vec();
    let marks = [lay * Point::new(inner, end), lay * Point::new(bib_out, end)];
    strap.lines = back.drawn(vec![drawn(line([b_in, b_out]), "Schulter", Look::Help), drawn(line(marks), "Trägerende an der Schnalle", Look::Help)]);
    strap.grain = Some((back.home * b_in.midpoint(low_out), unit(back.home * low_in - back.home * b_in)));
    let mut patch = back.part("Dreieck Trägerkreuz", Run::straight([top, corner, foot, top], None), 2);
    patch.outline = Line::polygon([top, corner, foot]).turned(back.home);
    patch.fold = true;
    patch.lines = back.drawn(vec![fold(top, foot)]);
    // On the back: the triangle, and the edge from it down to the side.
    let mut lines = vec![drawn(line([top, corner, foot]), "Dreieck Trägerkreuz", Look::Plain)];
    let edge = Run::bent(corner, Vec2::new(0.3, 1.0), back.side, Vec2::new(1.0, 0.6), None).line;
    if back.side.y > corner.y + 8.0 && back.side.x > corner.x + 2.0 {
        lines.push(drawn(edge, "Rückenkante", Look::Cut));
    }
    let on_back: Vec<Drawn> = back.drawn(lines).into_iter().filter(|d| on_piece(&back.outline, &d.line)).collect();
    let middle = 0.5 * (inner + bib_out);
    let knob = Point::new(middle, end + 3.0);
    let mut lines = vec![
        drawn(line([Point::new(0.0, bib_low), Point::new(bib_out, bib_low)]), "Latzkante", Look::Cut),
        drawn(line([Point::new(inner, end), at_in]), "Träger", Look::Help),
        drawn(line([Point::new(bib_out, end), at_out]), "Träger", Look::Help),
    ];
    lines.extend(button(knob, DOWN));
    let on_front: Vec<Drawn> = front.drawn(lines).into_iter().filter(|d| on_piece(&front.outline, &d.line)).collect();
    let change = |piece, lines| Change { piece, lines, ..Change::default() };
    let mut out =
        Outcome { changes: vec![change(back_piece, on_back), change(front_piece, on_front)], parts: vec![strap, patch], ..Outcome::default() };
    cm(&mut out, "End of the strap at the back", shut.length());
    cm(&mut out, "Edge of the triangle", corner.distance(top));
    cm(&mut out, "Strap at the shoulder, front", at_in.distance(at_out));
    cm(&mut out, "Strap at the shoulder, back", b_in.distance(b_out));
    cm(&mut out, "Strap from the shoulder to the bib", end - at_out.y);
    out.notes.push("The back edge is drawn: divide the back along it");
    Ok(out)
}

fn bridge(w: &Work<'_>, back: &Bodice, front: &Bodice, [back_piece, _]: [usize; 2]) -> Res<Outcome> {
    let [half, tall, rise, foot, from_neck, wide] = ["bridge", "tall", "rise", "foot", "fromNeck", "atTop"].map(|k| w.get(k));
    // What the front has between the strap and the armhole, the back has too.
    let rest = front.long - from_neck - wide;
    if rest < 0.0 || back.long < rest + wide + 0.2 {
        return Err("The strap is too wide for this shoulder: move it nearer to the neck".into());
    }
    let c = back.low;
    let level = if back.level.x > 0.5 { back.level } else { Vec2::new(1.0, 0.0) };
    let up = Vec2::new(level.y, -level.x);
    let a = c + half * level;
    let corner = a + tall * up;
    let top = Point::new(0.0, c.y - tall - rise);
    if top.y < 4.0 || foot > corner.distance(top) - 0.3 {
        return Err(NARROW.into());
    }
    let inner = corner + foot * unit(top - corner);
    let mut piece = back.part("Rückensteg", Run::default(), 2);
    piece.outline = Line::polygon([c, a, corner, top]).turned(back.home);
    piece.grain = Some((within(&piece.outline), back.home * Point::new(0.0, 1.0) - back.home * Point::ORIGIN));
    piece.fold = true;
    piece.lines = back.drawn(vec![fold(top, c)]);
    piece.notches = vec![back.home * inner];
    let at = |far: f64| back.neck + far * back.way;
    let (s_out, s_in) = (at(back.long - rest), at(back.long - rest - wide));
    let mut strap = back.part("Träger hinten", Run::default(), 4);
    strap.outline = Line::polygon([corner, inner, s_in, s_out]).turned(back.home);
    let (from, to) = (corner.midpoint(inner), s_in.midpoint(s_out));
    strap.grain = Some((back.home * from.midpoint(to), unit(back.home * from - back.home * to)));
    if crate::shape::crosses_itself(&strap.outline) {
        return Err(NARROW.into());
    }
    let lines = vec![
        drawn(line([a, corner, top]), "Rückensteg", Look::Plain),
        drawn(line([corner, s_out]), "Träger", Look::Help),
        drawn(line([inner, s_in]), "Träger", Look::Help),
    ];
    let lines: Vec<Drawn> = back.drawn(lines).into_iter().filter(|d| on_piece(&back.outline, &d.line)).collect();
    let mut out =
        Outcome { changes: vec![Change { piece: back_piece, lines, ..Change::default() }], parts: vec![piece, strap], ..Outcome::default() };
    cm(&mut out, "End of the strap at the bridge", foot);
    cm(&mut out, "Strap at the shoulder, back", s_in.distance(s_out));
    cm(&mut out, "Strap at the shoulder, front", wide);
    cm(&mut out, "Length of the strap", from.distance(to));
    out.notes.push("The lower edge of the back must be the upper edge of the band");
    out.notes.push("These straps can't be adjusted: leave more room at the waist to step in");
    Ok(out)
}

pub(super) fn hammer(w: &Work<'_>) -> Res<Outcome> {
    let (piece, back) = leg(w, 0).map_err(said)?;
    let (wide, spare) = (w.get("wide"), w.get("ends"));
    let long = back.side.length();
    let a = back.side.along(long - w.get("side")).ok_or(NARROW)?.p;
    let (upper, lower) = (a.y, a.y + wide);
    // The pocket sits on the dart; without one it sits on the crease.
    let dart = back.darts().into_iter().min_by(|x, y| x.tip.x.abs().total_cmp(&y.tip.x.abs()));
    let (tip, down) = match dart {
        Some(d) => (d.tip, unit(d.tip - d.a.midpoint(d.b))),
        None => (Point::new(0.0, 0.5 * (back.side.end().y + back.centre.start().y) + 11.0), DOWN),
    };
    let along = Vec2::new(-down.y, down.x);
    let g = tip + w.get("pocket") * down + w.get("aside") * along;
    let side_low = back.side.at_height(lower).ok_or(NARROW)?.p;
    let f = Point::new(side_low.x + w.get("level"), lower);
    let v = g - f;
    if v.y > -wide - 1.5 || upper > back.hem_height() - 10.0 {
        return Err("The loop must run up from the side to the pocket".into());
    }
    let v = unit(v);
    // The other edge lies on the side of the centre; both strips meet in the line the loop is folded at.
    let other = f + wide * Vec2::new(-v.y, v.x);
    let meet = other + (upper - other.y) / v.y * v;
    let turn = v.cross(along);
    if turn.abs() < 0.2 {
        return Err(NARROW.into());
    }
    let end = other + (g - other).cross(along) / turn * v;
    let shape = line([Point::new(a.x, upper), meet, end, g, f, Point::new(side_low.x, lower)]);
    let crease = line([f, meet]);
    if !on_piece(&back.outline(), &shape) || meet.x < a.x + 0.5 {
        return Err(NARROW.into());
    }
    // Laid open, the strap is straight: the slanted part folded back over the line.
    let open = Affine::reflect(f, meet - f);
    let (e, k) = (open * g, open * end);
    let double = Affine::reflect(f, Vec2::new(1.0, 0.0));
    let one = [Point::new(a.x - spare, upper), Point::new(k.x + spare, upper), Point::new(e.x + spare, lower), Point::new(side_low.x - spare, lower)];
    let [p0, p1, p2, p3] = one;
    let mut p = Part::new("Hammerschlaufe", Line::polygon([p0, p1, p2, double * p1, double * p0, p3]).without_doubles());
    p.lines = vec![fold(p3, p2), fold(f, meet), fold(f, double * meet)];
    p.grain = Some((within(&p.outline), Vec2::new(1.0, 0.0)));
    let lines = vec![drawn(shape, "Hammerschlaufe", Look::Plain), drawn(crease, "Umbruch", Look::Fold)];
    let mut out = Outcome { changes: vec![Change { piece, lines: on_leg(&back, lines), ..Change::default() }], parts: vec![p], ..Outcome::default() };
    cm(&mut out, "Width of the finished loop", wide);
    cm(&mut out, "Length of the finished loop along its outer edge", side_low.distance(f) + f.distance(g));
    cm(&mut out, "Length of the piece along its fold", p2.x - p3.x);
    out.notes.push("Sew one end into the side seam and the other under the lower edge of the pocket");
    Ok(out)
}
