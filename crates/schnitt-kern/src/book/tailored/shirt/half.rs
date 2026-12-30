//! Half a front or back with its centre exactly upright, and what is made from it.

use kurbo::{Affine, Point, Vec2};

use super::super::jacket::body::half;
use crate::book::clicks::within;
use crate::book::darts::shared::{Res, stays};
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Drawn, Part, Work};
use crate::lay_on::run::{end, start};
use crate::shape::{Line, backwards};

/// The centre may be this far off a straight line (cm).
const STRAIGHT: f64 = 0.3;

pub struct Half<'a> {
    pub t: Torso<'a>,
    /// From the common drawing to this one: the top of the centre is the origin, the centre runs straight down.
    pub turn: Affine,
}

impl<'a> Half<'a> {
    pub fn of(w: &Work<'a>, i: usize, role: Role) -> Res<Self> {
        let t = half(w, i, role)?;
        let centre = t.run(Role::Centre);
        let down = start(&centre) - end(&centre);
        let chord = Line::polyline([end(&centre), start(&centre)]);
        if centre.nodes.iter().any(|n| chord.nearest(n.p).is_none_or(|q| q.distance > STRAIGHT)) {
            return Err("The centre of this piece has to be straight, as if it were on the fold".into());
        }
        let turn = Affine::rotate(down.x.atan2(down.y)) * Affine::translate(-end(&centre).to_vec2());
        Ok(Self { t, turn })
    }

    pub fn run(&self, role: Role) -> Line {
        self.t.run(role).turned(self.turn)
    }

    /// The shoulder, which must have no dart.
    pub fn shoulder(&self) -> Res<Line> {
        if self.t.darts(Role::Shoulder).is_empty() {
            Ok(self.run(Role::Shoulder))
        } else {
            Err("The shoulder has a dart: turn it elsewhere first".into())
        }
    }

    /// From the page to here.
    pub fn to(&self) -> Affine {
        self.turn * self.t.to
    }

    /// A line that runs as the outline does here, on the page.
    pub fn page(&self, line: &Line) -> Line {
        self.t.page(&line.turned(self.turn.inverse()))
    }

    /// A line on the page.
    pub fn drawn(&self, line: &Line, name: &'static str, look: crate::book::Look) -> Drawn {
        Drawn { line: line.turned(self.to().inverse()), name, look }
    }

    /// The new part with this outline here. Its lines are those on `cloth`, where nothing moved; `ways` lead from the
    /// part to where it can have been.
    pub fn part(&self, name: &str, outline: &Line, cloth: Option<&Line>, ways: &[Affine]) -> Part {
        let lines = cloth.map_or(vec![], |c| self.t.base.lines_on(&self.page(c)));
        let (to, back) = (self.to(), self.to().inverse());
        let ways: Vec<Affine> = ways.iter().map(|m| back * *m * to).collect();
        let all = |p: Point| if ways.is_empty() { stays(p) } else { ways.iter().map(|m| *m * p).collect() };
        let mut part = self.t.base.part(name, self.page(outline), lines, &all);
        self.grain(&mut part);
        part
    }

    pub fn grain(&self, part: &mut Part) {
        let back = self.to().inverse();
        part.grain = Some((within(&part.outline), back * Point::new(0.0, 1.0) - back * Point::ZERO));
    }

    /// `part` laid aside by `by`, as seen here.
    pub fn aside(&self, part: Part, by: Vec2) -> Part {
        let back = self.to().inverse();
        part.turned(Affine::translate(back * by.to_point() - back * Point::ZERO))
    }
}

/// Mirrored at the upright line `x`.
pub fn mirrored(x: f64) -> Affine {
    Affine::new([-1.0, 0.0, 0.0, 1.0, 2.0 * x, 0.0])
}

/// `line` seen in the mirror at `x`, running the other way.
pub fn image(line: &Line, x: f64) -> Line {
    backwards(&line.turned(mirrored(x)))
}

/// Where `line` crosses the upright line at `x`, how far along it.
pub fn across(line: &Line, x: f64) -> Option<f64> {
    let up = Line::polyline([(x, -1e3), (x, 1e3)]);
    let p = crate::split::crossings(line, &up).into_iter().next();
    let touch = || line.nodes.iter().map(|n| n.p).find(|p| (p.x - x).abs() < 1e-6);
    p.or_else(touch).map(|p| crate::lay_on::run::far_along(line, p))
}
