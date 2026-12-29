//! The gussets of kimono sleeves. They are put together from what is cut off front, back and both halves
//! of the sleeve, on a middle line under the arm. Every edge gets the length of the one it is sewn to.

use kurbo::{Affine, Point, Vec2};

use super::circles;
use super::made::{Joint, Role};
use super::parts::Draft;
use super::run::{at, chain, close, end, long, start, straight};
use crate::shape::{Line, backwards};

/// What a gusset has to fit on one side, front or back.
#[derive(Clone, Debug, Default)]
pub(super) struct Edges {
    /// How far the corner is from the middle, and what the gusset is wide farther along: at the sleeve's
    /// elbow and hem, or at the hem of the piece.
    pub width: f64,
    pub below: [f64; 2],
    pub corner: Point,
    /// The piece's edge up the sleeve to the corner, and from there down the side.
    pub up: Line,
    pub down: Line,
}

/// The corners at the front and at the back, with the middle between them; the front one lies on the
/// corner of the front.
fn corners([front, back]: &[Edges; 2]) -> [Point; 2] {
    [front.corner, front.corner + Vec2::new(front.width + back.width, 0.0)]
}

/// The gusset with its edges at the front and at the back up the sleeve, those down the
/// piece, and what lies between their ends.
fn drawn([uf, ub]: [Line; 2], [df, db]: [Line; 2]) -> Draft {
    let across = |a: Point, b: Point| (a.distance(b) > 1e-6).then(|| straight(a, b));
    let (top, low) = (across(end(&uf), end(&ub)), across(end(&db), end(&df)));
    let (ub_back, df_back) = (backwards(&ub), backwards(&df));
    let mut around = vec![&uf];
    around.extend(&top);
    around.extend([&ub_back, &db]);
    around.extend(&low);
    around.push(&df_back);
    let mark = at(&db, 0.5 * long(&db)).unwrap_or(start(&db));
    let seams = vec![
        (Joint::FrontGussetSleeve, uf.clone()),
        (Joint::BackGussetSleeve, ub.clone()),
        (Joint::FrontGusset, df.clone()),
        (Joint::BackGusset, db.clone()),
    ];
    Draft::new(Role::Gusset, close(&around), vec![mark], seams)
}

/// Two triangles on each other: down to a point at the side, up to one at the sleeve.
pub(super) fn kite(edges: &[Edges; 2]) -> Option<Draft> {
    let [cf, cb] = corners(edges);
    let [up, down] = [|e: &Edges| long(&e.up), |e: &Edges| long(&e.down)].map(|of| edges.each_ref().map(of));
    let low = circles(cf, down[0], cb, down[1])?[0];
    let high = circles(cf, up[0], cb, up[1])?[1];
    Some(drawn([straight(cf, high), straight(cb, high)], [straight(cf, low), straight(cb, low)]))
}

/// The place `far` from `from` that lies `beside` the middle, which leans by `lean` for every cm up.
fn upwards(from: Point, middle: Point, beside: f64, lean: f64, far: f64) -> Option<Point> {
    // x = middle.x + beside - lean * h, y = middle.y - h.
    let (dx, dy) = (middle.x + beside - from.x, middle.y - from.y);
    let (a, b, c) = (1.0 + lean * lean, -(lean * dx + dy), dx * dx + dy * dy - far * far);
    let root = b * b - a * c;
    let h = (-b + root.max(0.0).sqrt()) / a;
    (root >= 0.0).then(|| Point::new(middle.x + beside - lean * h, middle.y - h))
}

/// A point down at the side, and up the whole underside of the sleeve to its hem. The middle leans to the
/// front.
pub(super) fn underside(edges: &[Edges; 2], lean: f64) -> Option<Draft> {
    let [cf, cb] = corners(edges);
    let middle = Point::new(cf.x + edges[0].width, cf.y);
    let down = edges.each_ref().map(|e| long(&e.down));
    let low = circles(cf, down[0], cb, down[1])?[0];
    let up = |e: &Edges, corner: Point, side: f64| {
        // From the corner by the elbow to the hem, each as long as on the piece.
        let nodes: Vec<Point> = e.up.nodes.iter().rev().map(|n| n.p).collect();
        let [a, b, c] = nodes.as_slice() else { return None };
        let elbow = upwards(corner, middle, side * e.below[0], lean, a.distance(*b))?;
        let hem = upwards(elbow, middle, side * e.below[1], lean, b.distance(*c))?;
        Some(Line::polyline([corner, elbow, hem]))
    };
    let ups = [up(&edges[0], cf, -1.0)?, up(&edges[1], cb, 1.0)?];
    Some(drawn(ups, [straight(cf, low), straight(cb, low)]))
}

/// A point up at the sleeve, and down the whole side to the hem of the piece.
pub(super) fn panel(edges: &[Edges; 2]) -> Option<Draft> {
    let [cf, cb] = corners(edges);
    let middle = Point::new(cf.x + edges[0].width, cf.y);
    let up = edges.each_ref().map(|e| long(&e.up));
    let high = circles(cf, up[0], cb, up[1])?[1];
    let down = |e: &Edges, corner: Point, side: f64| {
        let (a, b) = (start(&e.down), end(&e.down));
        let far = a.distance(b);
        let x = middle.x + side * e.below[0] - corner.x;
        let to = corner + Vec2::new(x, (far * far - x * x).max(0.0).sqrt());
        // The edge bows into the panel as it bows into the piece: mirrored on the straight line between its
        // ends. The back is drawn turned over, which mirrors it already.
        let over = if side < 0.0 { Affine::reflect(a, b - a) } else { Affine::IDENTITY };
        let turn = (b - a).cross(to - corner).atan2((b - a).dot(to - corner));
        let by = Affine::translate(corner - a) * Affine::rotate_about(turn, a) * over;
        chain(&[&e.down.turned(by)])
    };
    let downs = [down(&edges[0], cf, -1.0), down(&edges[1], cb, 1.0)];
    Some(drawn([straight(cf, high), straight(cb, high)], downs))
}

/// Half a kite: the corner, and a straight edge in the middle that is sewn to the other piece, `side` long down
/// along its side and `under` long up along its sleeve.
pub(super) fn half(edges: &Edges, [side, under]: [f64; 2], back: bool) -> Option<Draft> {
    let corner = edges.corner;
    let (up, down) = (long(&edges.up), long(&edges.down));
    // Down along the middle; the front has it on its right.
    let low = Point::new(corner.x, corner.y + down);
    let high = circles(low, side + under, corner, up)?[1];
    let middle = high.lerp(low, under / (side + under));
    let (raise, fall) = (straight(corner, high), straight(corner, low));
    let (sleeve, body) = (straight(middle, high), straight(middle, low));
    let own = if back { [Joint::BackGussetSleeve, Joint::BackGusset] } else { [Joint::FrontGussetSleeve, Joint::FrontGusset] };
    let other = if back { [Joint::FrontGussetSleeve, Joint::FrontGusset] } else { [Joint::BackGussetSleeve, Joint::BackGusset] };
    let seams = vec![(own[0], raise.clone()), (own[1], fall.clone()), (other[0], sleeve), (other[1], body)];
    let around = close(&[&raise, &straight(high, middle), &straight(middle, low), &backwards(&fall)]);
    Some(Draft::new(Role::Gusset, around, vec![middle], seams))
}
