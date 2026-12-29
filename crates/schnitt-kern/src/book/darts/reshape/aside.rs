//! A dart that keeps its width and lies farther to the side.

use kurbo::{Affine, Point, Vec2};

use crate::book::darts::shared::{Base, Res, centre, replaced_segments};
use crate::book::darts::turning::bare;
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Change, Inner, NO_ROOM, Outcome, Unit, Work};
use crate::closed::{OpenDart, open_darts};
use crate::lay_on::run::{between, chain, cut, end, long, start};
use crate::measure::{length, seam_line, seams};
use crate::shape::{Line, Node, crosses_itself};
use crate::split::{darts, moved as moved_to};

/// A drawn dart belongs to the bust dart when one of its tips is no farther from it than this (cm).
const BELOW: f64 = 8.0;
/// The cosine of the slant up to which a seam runs up and down.
const STEEP: f64 = 0.8;

/// A place on the centre of the clicked piece and the direction down it. When it is no front or back, that of its
/// longest straight seam up and down.
fn axis(w: &Work<'_>, outline: &Line) -> Res<(Point, Vec2)> {
    let up = w.taken(0).and_then(|t| t.1.up);
    if let Ok(t) = Torso::of(w, 0, None) {
        let run = t.page(&t.run(Role::Centre));
        let (a, b) = (start(&run), end(&run));
        let v = up.map_or((b - a).normalize(), |u| -u.normalize());
        return Ok((a.midpoint(b), v));
    }
    let up = up.unwrap_or(Vec2::new(0.0, -1.0)).normalize();
    let upright = seams(outline)
        .into_iter()
        .filter(|s| length(&seam_line(outline, s)) - s.start.distance(s.end) < 0.01)
        .filter(|s| (s.end - s.start).normalize().dot(up).abs() > STEEP)
        .filter(|s| !open_darts(outline).iter().any(|d| d.tip.distance(s.start) < 0.1 || d.tip.distance(s.end) < 0.1))
        .max_by(|a, b| a.length.total_cmp(&b.length));
    match upright {
        Some(s) => Ok((s.start.midpoint(s.end), -up)),
        None => centre(outline).ok_or_else(|| NO_ROOM.into()),
    }
}

/// Which end of a dart lies farther from the centre of the clicked piece.
pub fn far_end(w: &Work<'_>, outline: &Line, d: &OpenDart) -> Res<usize> {
    let (p, v) = axis(w, outline)?;
    let off = d.ends.map(|e| v.cross(e - p).abs());
    // At the side itself the lower one.
    Ok(if (off[0] - off[1]).abs() < 0.05 * d.mouth() { usize::from((d.ends[1] - d.ends[0]).dot(v) > 0.0) } else { usize::from(off[1] > off[0]) })
}

pub fn moved(w: &Work<'_>, base: &Base<'_>, dart: &OpenDart) -> Res<Outcome> {
    let by = w.get("aside");
    let outline = &base.piece.outline;
    let (p, v) = axis(w, outline)?;
    let side = Vec2::new(-v.y, v.x);
    let side = if side.dot(dart.tip - p) < 0.0 { -side } else { side };
    let shift = side * by;
    let mut tip = dart.tip + shift;

    // The edge from the one leg around to the other.
    let mut line = outline.clone();
    let i = line.nodes.iter().position(|n| n.p.distance(dart.tip) < 1e-6).ok_or(NO_ROOM)?;
    line.start_at(i);
    let n = line.nodes.len();
    let mut run = between(&line, 1, n - 1);
    let ends = [end(&run), start(&run)];
    let own = ends.iter().all(|e| dart.ends.iter().any(|d| d.distance(*e) < 1e-6));
    if !own {
        return Err("The legs of this dart have points between: draw them straight first".into());
    }
    // The far leg is the one at the side.
    let far_starts = dart.ends.get(far_end(w, outline, dart)?).is_some_and(|e| e.distance(start(&run)) < 1e-6);
    if w.on("along") && by.abs() > 1e-6 {
        let cm = by.abs();
        let whole = long(&run);
        // What lies between the old and the new mouth goes to the other side of the dart.
        let from_start = far_starts == (by > 0.0);
        let bits = cut(&run, if from_start { cm } else { whole - cm }).ok_or("The edge has no room for the dart there")?;
        let [a, b] = bits;
        // Straight on across the old mouth: so the dart moves along the edge as it is.
        let goes = if from_start { end(&a) - start(&a) } else { start(&b) - end(&b) };
        run = if from_start {
            chain(&[&b, &a.turned(Affine::translate(end(&b) - start(&a)))])
        } else {
            chain(&[&b.turned(Affine::translate(start(&a) - end(&b))), &a])
        };
        tip = dart.tip + goes;
    }
    // The leg at the centre counts; the other one gets as long.
    let (near, far) = if far_starts { (end(&run), start(&run)) } else { (start(&run), end(&run)) };
    let leg = near.distance(tip);
    let to = tip + (far - tip).normalize() * leg;
    if let Some(k) = if far_starts { run.nodes.first_mut() } else { run.nodes.last_mut() } {
        *k = moved_to(*k, to);
    }
    let mut nodes = vec![Node::corner(tip)];
    nodes.extend(run.nodes);
    let new = Line { nodes, closed: true };
    if crosses_itself(&new) {
        return Err(NO_ROOM.into());
    }

    // The dart drawn below goes along.
    let given = &base.given.piece;
    let below: Vec<_> =
        darts(given).into_iter().filter(|d| d.other.is_some_and(|o| [o, d.tip].iter().any(|t| t.distance(dart.tip) < BELOW))).collect();
    let mut inner = base.inner(&new);
    for (from, line) in given.inner.iter().enumerate() {
        let on = |p: Point| below.iter().any(|d| d.legs.iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < 0.02)));
        if line.iter_segments().all(|s| on(kurbo::ParamCurve::eval(&s, 0.5))) {
            inner.retain(|i| i.from != from);
            inner.push(Inner { line: line.turned(Affine::translate(tip - dart.tip)), from, divided: false });
        }
    }
    let mut out = Outcome::default();
    out.say("Width of the dart before", dart.mouth(), Unit::Cm);
    out.say("Width of the dart now", near.distance(to), Unit::Cm);
    out.say("Length of the dart before", dart.ends[0].distance(dart.tip), Unit::Cm);
    out.say("Length of the dart now", leg, Unit::Cm);
    out.say("Edge without the darts before", bare(outline, &[]), Unit::Cm);
    out.say("Edge without the darts after", bare(&new, &[]), Unit::Cm);
    out.changes.push(Change {
        piece: base.index,
        segments: replaced_segments(&new, &given.outline),
        inner: Some(inner),
        outline: Some(new),
        ..Change::default()
    });
    out.notes.push("Check the edge at the dart: close the dart on paper and even the edge out");
    Ok(out)
}
