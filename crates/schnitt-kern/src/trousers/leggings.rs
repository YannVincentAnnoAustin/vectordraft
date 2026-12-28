//! Leggings from measures: front and back in one piece, without a side seam, smaller than the body by what the
//! cloth stretches.

use kurbo::{Point, Vec2};

use super::TrouserError;
use super::run::{Run, pt, solved, unit};

/// The body's measures (cm), and how they are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leggings {
    pub hip: f64,
    pub calf: f64,
    pub ankle: f64,
    /// From the waist to the sole, and from the waist to the crotch.
    pub side: f64,
    pub rise: f64,
    /// By how much the cloth stretches (share).
    pub stretch: f64,
    /// The hem is so far above the sole.
    pub shorter: f64,
    /// Cut on above the waist to take the elastic.
    pub elastic: f64,
}

/// Leggings, the crease and the middle of the side at x 0 and the waist at y 0; the back is on the left.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub outline: Run,
    /// The inner seams in front and behind.
    pub inseams: [f64; 2],
    /// The centre seams in front and behind.
    pub centres: [f64; 2],
    /// Where the waist is, below the casing.
    pub waist: Run,
    pub knee: f64,
    pub crotch: f64,
    pub widths: [f64; 3],
}

/// The inner seam from the crotch over the knee and the calf to the hem; `to` 1 in front, -1 behind.
fn inseam(tip: Point, knee: f64, calf: Point, hem: Point) -> Run {
    // About 2 cm in at the knee from the straight way, at the calf no more than the calf needs.
    let on = tip.lerp(calf, (knee - tip.y) / (calf.y - tip.y));
    let k = on - Vec2::new(2.0 * on.x.signum(), 0.0);
    let way = unit(unit(k - tip) + unit(calf - k));
    let low = unit(unit(calf - k) + unit(hem - calf));
    let half = k - 0.45 * k.distance(tip) * way;
    let mut out = Run::curve(tip, tip.lerp(half, 0.6), half, k, None).then(Run::bent(k, way, calf, low, None)).then(Run::bent(
        calf,
        low,
        hem,
        hem - calf,
        None,
    ));
    out.line.nodes.iter_mut().skip(1).take(2).for_each(|n| n.smooth = true);
    out
}

pub fn leggings(m: &Leggings) -> Result<Drawn, TrouserError> {
    let less = |v: f64| v * (1.0 - m.stretch);
    let (hip, calf, ankle, rise) = (less(m.hip), less(m.calf), less(m.ankle), less(m.rise));
    let inner = m.side - m.rise;
    let knee = 0.4 * inner;
    let low = rise + inner - m.shorter;
    let calf_at = rise + 1.5 * knee;
    if [hip, calf, ankle, rise, inner].iter().any(|v| *v < 5.0) || low < rise + 3.0 {
        return Err(TrouserError::NoRoom);
    }
    let seat = rise - (0.05 * hip + 3.0);
    let front = pt(0.25 * hip + 0.05 * hip + 1.5, rise);
    let hem = |way: f64| pt(way * (0.5 * ankle - 1.0), low);
    let at_calf = |way: f64| pt(way * 0.5 * calf, calf_at);
    let above = |r: Run| match r.at_height(low) {
        // Shorter ones end where the seam is at that height.
        Some(at) if low < calf_at => r.split(&at).0,
        _ => r,
    };
    let leg = |tip: Point, way: f64| {
        above(inseam(tip, rise + knee, at_calf(way), if low > calf_at { hem(way) } else { pt(way * 0.5 * calf, calf_at + 1.0) }))
    };
    let one = leg(front, 1.0);
    // The back's inner seam is as long as the front's: its upper end goes up or down on the line to the calf.
    let (c, tip) = (at_calf(-1.0), pt(-0.25 * hip - 0.1 * hip, rise));
    let way = tip - c;
    let share = solved(0.5, 1.5, |s| leg(c + s * way, -1.0).length() - one.length()).ok_or(TrouserError::NoRoom)?;
    let behind = c + share * way;
    let two = leg(behind, -1.0);

    let (f, b) = (0.25 * hip, -0.25 * hip);
    let (top_f, side, top_b) = (pt(f - 1.0, 0.0), pt(0.0, -1.75), pt(b + 3.0, 0.0));
    let half = pt(f, rise - 0.5 * (front.x - f));
    let on = pt(f, seat);
    let centre = |top: Point| Run::curve(top, top.lerp(on, 2.0 / 3.0), on - unit(on - top) * 1.0, on, None);
    let bow = |a: Point, down: Vec2, b: Point, into: Vec2| {
        Run::curve(a, a + 0.62 * (b.y - a.y).abs().max(2.0) * unit(down), b - 0.6 * (b.x - a.x).abs() * unit(into), b, None)
    };
    let down = on - top_f;
    let front_centre = centre(top_f).then(bow(on, down, front, front - half));
    let on_b = pt(b, seat);
    let lean = on_b - top_b;
    let back_top = top_b - 4.5 * unit(lean);
    let crotch = behind;
    let back_centre = Run::straight([back_top, on_b], None).then(bow(on_b, lean, crotch, Vec2::new(-1.0, 0.03)));
    let waist = Run::bent(back_top, Vec2::new(-lean.y, lean.x) * -1.0, side, Vec2::new(1.0, 0.0), None).then(Run::bent(
        side,
        Vec2::new(1.0, 0.0),
        top_f,
        Vec2::new(down.y, -down.x),
        None,
    ));
    // Up along the centre seams, as wide as the elastic.
    let up = |p: Point, lean: Vec2| p - m.elastic / unit(lean).y.max(0.5) * unit(lean);
    let (a, z) = (up(back_top, lean), up(top_f, down));
    let casing = if m.elastic > 0.05 { waist.fitted(a, z) } else { waist.clone() };
    let raise = |top: Point, r: &Run| if m.elastic > 0.05 { Run::straight([top, r.start()], None).then(r.clone()) } else { r.clone() };
    let (front_centre, back_centre) = (raise(z, &front_centre), raise(a, &back_centre));
    let hem = Run::straight([one.end(), two.end()], None);
    let mut outline = casing.then(front_centre.clone()).then(one.clone()).then(hem.clone()).then(two.back()).then(back_centre.back());
    outline.line.nodes.pop();
    outline.line.closed = true;
    let wide = |y: f64| Some(one.at_height(y)?.p.x - two.at_height(y)?.p.x);
    Ok(Drawn {
        outline,
        inseams: [one.length(), two.length()],
        centres: [front_centre.length(), back_centre.length()],
        waist,
        knee: rise + knee,
        crotch: rise,
        widths: [0.5 * hip, wide(rise + knee).unwrap_or(0.0), hem.length()],
    })
}
