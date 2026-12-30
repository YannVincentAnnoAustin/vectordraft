//! How the ground of a piece moves below the armhole: its two sides and its dart by the table, and what lies
//! between them evenly. All moves are forwards and up.

use kurbo::{Point, Vec2};

use super::super::anatomy::{Anatomy, Hand, at};
use super::Sheet;
use super::chain::{Link, Role};
use super::shoulder::APART;
use super::warp::Smooth;
use crate::shape::Line;

/// Upper ends of sides this near to the underarm are at it (cm).
pub(super) const LEVEL: f64 = 3.0;

/// How a side moves at each height.
#[derive(Clone, Debug, Default)]
struct Column {
    across: Smooth,
    up: Smooth,
}

pub(super) struct Ground<'a> {
    line: &'a Line,
    part: &'a Anatomy,
    /// The left side and the right one.
    columns: [Column; 2],
    /// The side that is sewn, farther from the centre.
    outer: Hand,
    pub dart: Vec2,
    /// Where across the piece a dart opens into the hem.
    place: Option<f64>,
}

impl Ground<'_> {
    /// How the side `hand` moves at the height `y`.
    pub fn side(&self, hand: Hand, y: f64) -> Vec2 {
        let [left, right] = &self.columns;
        let c = if hand == Hand::Left { left } else { right };
        Vec2::new(c.across.value(y), c.up.value(y))
    }

    pub fn at(&self, p: Point) -> Vec2 {
        let (a, b) = (self.side(Hand::Left, p.y), self.side(Hand::Right, p.y));
        let up = self.side(self.outer, p.y).y;
        let t = share(self.part, self.line, p);
        let one = |a: f64, d: f64, b: f64| {
            let dart = self.place.map(|t| (t, d));
            Smooth::new(&[Some((0.0, a)), Some((1.0, b)), dart].into_iter().flatten().collect::<Vec<_>>(), 0.05).value(t)
        };
        Vec2::new(one(a.x, self.dart.x, b.x), one(a.y, up, b.y))
    }
}

/// How far across piece `part` the point `p` is, from 0 at its left side to 1 at its right one.
pub(super) fn share(part: &Anatomy, line: &Line, p: Point) -> f64 {
    let (a, b) = (part.x_at(line, Hand::Left, p.y), part.x_at(line, Hand::Right, p.y));
    ((p.x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0)
}

impl Sheet<'_> {
    /// The ground of piece `link`; `tops` is how the upper ends of its left and its right side move.
    pub fn ground_of<'a>(&'a self, link: &Link, part: &'a Anatomy, tops: [Vec2; 2]) -> Ground<'a> {
        let front = self.chain.is_front(link.piece);
        let [left, right] = tops;
        let columns = [self.column(link, Hand::Left, part, left), self.column(link, Hand::Right, part, right)];
        let [ahead, up] = if front { self.jumps.dart } else { self.jumps.back_dart };
        Ground {
            line: self.line(link.piece),
            part,
            columns,
            outer: link.inner(front).other(),
            dart: Vec2::new(ahead, up) * self.count,
            place: self.dart_place(link, part),
        }
    }

    /// How the side `hand` moves below its upper end, which moves by `top`.
    fn column(&self, link: &Link, hand: Hand, part: &Anatomy, top: Vec2) -> Column {
        let (j, line) = (&self.jumps, self.line(link.piece));
        let (under, waist) = self.chain.levels(link.piece);
        let half = self.half_panel();
        let role = link.role(hand);
        let across = match role {
            Role::Edge => j.edge,
            Role::FrontPart => [j.dart[0]; 3],
            Role::FrontSide => j.side.map(|v| -v - half),
            Role::PanelBack => [-j.panel; 3],
            Role::BackSide => j.back_side.map(|v| v + half),
            Role::BackPart => [j.back_dart[0]; 3],
            Role::PanelFront | Role::Centre => [0.0; 3],
        };
        let (high, low) = part.ends(hand).map_or((under, waist), |(a, b)| (at(line, a).y, at(line, b).y));
        // What a pocket that is cut in from the side takes above is added below.
        let cut = if role == Role::FrontSide && self.pocket(link, hand, part).is_some() { j.pocket_up } else { 0.0 };
        let hem = match role {
            _ if (low - waist).abs() < LEVEL => j.waist_up,
            Role::Edge => -j.edge_down,
            _ => -j.hem_down - cut,
        };
        let of = |[chest, middle, foot]: [f64; 3], first: f64| {
            let mut all = vec![];
            if (high - under).abs() > LEVEL {
                all.push((high, first));
            }
            all.extend([(low, self.times(foot)), (under, self.times(chest)), (waist, self.times(middle))]);
            Smooth::new(&all, APART)
        };
        Column { across: of(across, top.x), up: of([0.0, j.waist_up, hem], top.y) }
    }

    /// The dart that a pocket cut in from the side `hand` makes: its mouth lies on that side below the waist.
    pub fn pocket(&self, link: &Link, hand: Hand, part: &Anatomy) -> Option<usize> {
        let line = self.line(link.piece);
        let n = line.nodes.len().max(1);
        let (_, waist) = self.chain.levels(link.piece);
        let side = part.segs(part.side(hand));
        let on = |k: usize| (side.contains(&k) || side.contains(&((k + n - 1) % n))) && at(line, k).y > waist;
        let (_, low) = part.ends(hand)?;
        part.darts.iter().position(|d| d.mouth.iter().all(|k| on(*k) && *k != low))
    }

    fn dart_place(&self, link: &Link, part: &Anatomy) -> Option<f64> {
        let line = self.line(link.piece);
        let n = line.nodes.len().max(1);
        let hem = part.segs(&part.hem);
        let d = part.darts.iter().find(|d| d.mouth.iter().any(|k| hem.contains(k) || hem.contains(&((k + n - 1) % n))))?;
        let [a, b] = d.mouth;
        Some(share(part, line, at(line, a).midpoint(at(line, b)))).filter(|t| (0.1..0.9).contains(t))
    }

    /// The sides go no farther out at the waist than to a straight line. Says whether that was needed.
    pub fn straighten(&mut self) -> bool {
        let mut room = f64::MAX;
        for link in &self.chain.links {
            for hand in Hand::BOTH.into_iter().filter(|h| matches!(link.role(*h), Role::FrontSide | Role::BackSide)) {
                let Some(part) = self.plan.parts.get(link.piece) else { continue };
                let (line, (under, waist)) = (self.line(link.piece), self.chain.levels(link.piece));
                let hem = part.ends(hand).map_or(waist, |(_, b)| at(line, b).y);
                if hem < waist + LEVEL {
                    return false;
                }
                let x = |y: f64| part.x_at(line, hand, y);
                let straight = x(under) + (x(hem) - x(under)) * (waist - under) / (hem - under).max(1e-6);
                room = room.min((straight - x(waist)) * if hand == Hand::Right { 1.0 } else { -1.0 });
            }
        }
        let (n, room) = (self.count, room.max(0.0));
        let mut needed = false;
        for [chest, waist, hem] in [&mut self.jumps.side, &mut self.jumps.back_side] {
            let even = 0.5 * (*chest + *hem);
            if (*waist - even) * n > room + 1e-9 {
                *waist = even + room / n;
                needed = true;
            }
        }
        needed
    }
}
