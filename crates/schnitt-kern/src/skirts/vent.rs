//! A vent at the centre back, and the lining that goes with it: its two backs differ there.

use kurbo::{Point, Vec2};

use super::{Half, Hem, SkirtError, arrives, bow, first, hemmed, last};
use crate::made::curve::chain;
use crate::measure::length;
use crate::shape::Line;

/// The measures of a vent (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vent {
    pub high: f64,
    pub wide: f64,
    /// How much higher its upper edge is at the centre than at the outer corner.
    pub slope: f64,
}

/// The back `half` with a vent at its centre: the skirt, and where the vent is folded or lapped.
pub fn vented(half: &Half, v: Vent) -> Result<(Half, Line), SkirtError> {
    let (low, top) = (first(&half.centre), half.top());
    if v.high + v.slope > low.y - top.y - 2.0 {
        return Err(SkirtError::NoRoom);
    }
    let up = |x: f64, y: f64| low + Vec2::new(-x, -y);
    let hem = chain(&[half.hem.clone(), Line::polyline([low, up(v.wide, 0.0)])]);
    let centre = Line::polyline([up(v.wide, 0.0), up(v.wide, v.high), up(0.0, v.high + v.slope), top]);
    Ok((Half { hem: joined(hem), centre, ..half.clone() }, Line::polyline([low, up(0.0, v.high + v.slope)])))
}

/// A hem that runs on straight has no point where the centre was.
fn joined(mut hem: Line) -> Line {
    let n = hem.nodes.len();
    let straight = n > 2
        && hem.nodes.get(n - 3..).is_some_and(
            |w| matches!(w, [a, b, c] if a.h_out == a.p && b.h_in == b.p && (b.p - a.p).normalize().cross((c.p - b.p).normalize()).abs() < 1e-9),
        );
    if straight {
        hem.nodes.remove(n - 2);
    }
    hem
}

/// The measures of the lining (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lining {
    /// Shorter at the hem.
    pub shorter: f64,
    /// Wider at the centre back.
    pub ease: f64,
    /// Higher there at the waist.
    pub up: f64,
    /// The vent of the skirt; none leaves the centre plain.
    pub vent: Option<Vent>,
}

/// The lining of the back `half`: for the side with the underlap (`under`) or for the one whose vent is
/// turned in.
pub fn back_lining(half: &Half, l: &Lining, under: bool) -> Result<Half, SkirtError> {
    let short = hemmed(half, -l.shorter, -l.shorter, Hem::Curved)?;
    let low = first(&short.centre);
    let start = Point::new(half.top().x - l.ease, half.top().y - l.up);
    let mut waist = short.waist.clone();
    if let Some(w) = waist.first_mut() {
        *w = bow(start, Vec2::new(1.0, 0.0), last(w), arrives(w));
    }
    let out = |x: f64, y: f64| Point::new(-x, y);
    let end = first(&half.centre).y;
    let extended = |x: f64| chain(&[short.hem.clone(), Line::polyline([low, out(x, low.y)])]);
    let (hem, centre) = match l.vent {
        None => (extended(l.ease), Line::polyline([out(l.ease, low.y), start])),
        Some(v) if under => {
            // The underlap is lined as well, from a little above the vent's end on.
            let (x, y) = (v.wide + l.ease, end - v.high - v.slope - 1.0);
            (extended(x), Line::polyline([out(x, low.y), out(x, y), out(l.ease, y), start]))
        }
        Some(v) => {
            // What is turned in stays free of lining, but for the 2 cm it is sewn on.
            let x = v.wide - 2.0 - l.ease;
            let y = end - v.high + 1.0;
            let long = length(&short.hem);
            if x > long - 5.0 || y > low.y - 1.0 {
                return Err(SkirtError::NoRoom);
            }
            let hem = if x > 0.0 { crate::made::curve::part(&short.hem, 0.0, long - x) } else { extended(-x) };
            let foot = last(&hem);
            (hem, Line::polyline([foot, Point::new(foot.x, y), out(l.ease, y), start]))
        }
    };
    Ok(Half { waist, hem: joined(hem), centre, ..short })
}
