//! What the darts take up gathered: into a seam or a slash beside the bust point, or into one side of the
//! waist dart.

use kurbo::{Affine, Point, Vec2};

use super::bust::{Bust, Moves, Open, REACH};
use super::cuts::{Course, Extra, Widths, plain, region, slash, wide};
use super::{BUST, FRONT};
use crate::book::darts::shared::{Res, on_cloth};
use crate::book::shape::torso::Role;
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::{Bit, Join, bridged, outline, wedge};
use crate::lay_on::run::{at, chain, end, far_along, hit, long, part, pulled_at_start, start, straight};
use crate::shape::{Line, Node, backwards};
use crate::split::crossings;

const FORMS: &[(&str, &str)] =
    &[("round", "Seam from the Neck to the Side"), ("slash", "Slash at the Centre"), ("waist", "One Side of the Waist Dart"), ("own", "My Own Line")];

/// The rounded seam comes to the side this steeply.
const FALL: f64 = 0.25;
/// The cut for extra width lies this far within the last notch (cm).
const INSIDE: f64 = 2.0;
/// The end of a drawn line may be this far from the edge (cm).
const NEAR: f64 = 0.5;

pub const GATHER: &str = "Gather the wider edge between the notches to the length above";
pub const GATHER_TO: &str = "Gather to";
pub const GATHER_FROM: &str = "Length of the edge that is gathered";

pub fn kind() -> Kind {
    Kind {
        key: "bustGathers",
        label: "Darts Gathered into a Seam or a Slash",
        chapter: BUST,
        about: "The darts close, and their width is gathered into a seam, into a slash that ends in the piece, or into one side of the waist dart.",
        asks: vec![Ask::one(Pick::Piece, FRONT), Ask::maybe(Pick::Line, "Your own seam or slash, if you have drawn it")],
        fields: vec![
            Field::choice("form", "Gathers Go into", FORMS),
            Field::cm("beside", "Seam Begins beside the Centre by", 3.0, 0.5, 12.0).with("form", 0),
            Field::cm("down", "Straight Down from the Neck by", 16.0, 1.0, 40.0).with("form", 0),
            Field::cm("side", "At the Side above the Hem by", 6.0, 0.5, 40.0).with("form", 0),
            Field::cm("last", "Gathers End before the Side by", 10.0, 1.0, 30.0).with("form", 0),
            Field::cm("low", "Slash below the Neck by", 12.0, 1.0, 40.0).with("form", 1),
            Field::count("cuts", "Number of Cuts", 3.0, 1.0, 8.0).with("form", 2),
            Field::cm("reach", "Gathers on Either Side of the Bust", 8.0, 1.0, 30.0).with("form", 3),
            Field::cm("more", "Extra Width for Each Cut", 2.0, 0.0, 12.0).starting("form", &[2.0, 3.0, 3.0, 0.0]),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    if let Some((t, _)) = w.taken(1) {
        let line = t.line.as_ref().ok_or(NO_ROOM)?;
        return own(w, line);
    }
    let b = Bust::of(w)?;
    let mut out = match w.count("form") {
        0 => round(w, &b)?,
        1 => at_centre(w, &b)?,
        2 => waist(w, &b)?,
        _ => return Err("Click the line you have drawn as well".into()),
    };
    noted(&mut out, &b);
    Ok(out)
}

/// What there is to say about the darts of the front.
pub fn noted(out: &mut Outcome, b: &Bust<'_>) {
    if b.led {
        out.notes.push("The darts were led on to the bust point first, where the longer one ends");
    }
    if b.t.base.given.piece.inner.len() > crate::split::darts(&b.t.base.given.piece).len() + 40 {
        return;
    }
    if crate::split::darts(&b.t.base.given.piece).iter().any(|d| d.other.is_some()) {
        out.notes.push("The dart drawn inside the piece stayed as it is. To use it, cut the piece at the waist first");
    }
}

/// The parts of a front divided by a seam, with their gathers.
pub struct Halves<'n> {
    pub plain: &'n str,
    pub wide: &'n str,
}

/// Both sides of a seam over the open front, the one with the bust point wider. The edge before the opening
/// stays, or with `second` the one behind it.
pub fn seam(b: &Bust<'_>, o: &Open<'_>, c: &Course<'_>, w: &Widths, (names, second): (&Halves<'_>, bool)) -> Res<Outcome> {
    let mut out = Outcome::default();
    let (line, moves) = plain(o, c, Affine::IDENTITY)?;
    let made = wide(o, c, w, second)?;
    let [n1, n2] = w.notches;
    let mut one = b.part(names.plain, &line, &moves);
    let mut two = b.part(names.wide, &made.outline, &made.moves);
    for (cm, by) in [(n1, made.ends[0]), (n2, made.ends[1])] {
        let p = at(c.line, cm).ok_or(NO_ROOM)?;
        one.notches.push(b.point_on_page(p));
        two.notches.push(b.point_on_page(by * p));
    }
    out.say("Seam up to the first notch, on both parts", n1, Unit::Cm);
    out.say(GATHER_TO, n2 - n1, Unit::Cm);
    out.say(GATHER_FROM, long(&made.wide), Unit::Cm);
    out.say("Seam behind the second notch, on both parts", long(c.line) - n2, Unit::Cm);
    out.parts = vec![one, two];
    out.notes.push(GATHER);
    Ok(out)
}

/// Where the line lies straight below the bust point, or nearest to it.
pub fn below(line: &Line, tip: Point) -> f64 {
    hit(line, tip, Vec2::new(0.0, 1.0)).unwrap_or_else(|| far_along(line, tip))
}

/// The front with the waist dart closed, open at the shoulder; its centre stays.
pub fn worn<'b>(b: &'b Bust<'_>) -> Res<Open<'b>> {
    b.open(b.shoulder_dart(), b.role(Role::Centre)[0] + 0.1)
}

/// The place on the side seam that is `cm` above the hem.
pub fn up_side(o: &Open<'_>, cm: f64) -> Res<f64> {
    let [a, z] = o.role(Role::Side);
    if cm > z - a - 1.0 {
        return Err("The side seam is too short for that".into());
    }
    Ok(z - cm)
}

/// The rounded seam: straight down beside the centre and on to the side.
fn round(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let o = worn(b)?;
    let [n0, n1] = b.role(Role::Neck);
    let neck = o.arc(n0, n1)?;
    let x = start(&neck).x + w.get("beside");
    let cm = hit(&neck, Point::new(x, start(&neck).y + 50.0), Vec2::new(0.0, -1.0))
        .ok_or("The neck is narrower than that: begin the seam nearer to the centre")?;
    let top = at(&neck, cm).ok_or(NO_ROOM)?;
    let to = up_side(&o, w.get("side"))?;
    let (low, last) = (top + Vec2::new(0.0, w.get("down")), o.point(to)?);
    let (dx, dy) = (last.x - low.x, last.y - low.y);
    if dy < 2.0 || dx < 4.0 {
        return Err("The seam has no room to swing to the side. End its straight part higher".into());
    }
    let nodes =
        vec![Node::new(low, low, low + Vec2::new(0.0, 0.7 * dy)), Node::new(last, last - Vec2::new(0.6 * dx, (0.6 * FALL * dx).min(0.5 * dy)), last)];
    let line = chain(&[&straight(top, low), &Line { nodes, closed: false }]);
    let q = below(&line, b.tip);
    if at(&line, q).is_none_or(|p| p.y < b.tip.y + 0.5) {
        return Err("The seam has to run below the bust point. End its straight part lower, or the seam lower at the side".into());
    }
    let whole = long(&line);
    let notches = [w.get("down"), whole - w.get("last")];
    let extra = Extra { cm: notches[1] - INSIDE, pivot: b.notch(), open: w.get("more") };
    if q >= extra.cm - 0.3 || q <= notches[0] + 0.3 {
        return Err("The gathers end before they are below the bust. Let them end nearer to the side, or end the straight part higher".into());
    }
    let widths = Widths { at: vec![(q, 1.0)], extra: Some(extra), notches };
    let course = Course { line: &line, from: n0 + cm, to };
    seam(b, &o, &course, &widths, (&Halves { plain: "Vorderteil Mitte", wide: "Vorderteil Seite" }, false))
}

/// What comes of a slash: the front changed.
pub fn slashed(b: &Bust<'_>, made: &super::cuts::Slashed) -> Outcome {
    let mut out = Outcome::default();
    out.changes.push(b.change(&made.outline, &made.moves));
    out
}

fn at_centre(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let o = worn(b)?;
    let [c0, c1] = b.role(Role::Centre);
    let centre = o.arc(c0, c1)?;
    let y = end(&centre).y + w.get("low");
    let inner = o.mouth()[0];
    if y > b.tip.y - 1.0 {
        return Err("The slash has to lie above the bust point".into());
    }
    if y < inner.y + 1.0 {
        return Err("The slash lies too near to the shoulder. Set it lower".into());
    }
    let from = hit(&centre, Point::new(b.tip.x, y), Vec2::new(-1.0, 0.0)).ok_or(NO_ROOM)?;
    let first = at(&centre, from).ok_or(NO_ROOM)?;
    let line = straight(first, inner.lerp(b.tip, (y - inner.y) / (b.tip.y - inner.y)));
    let half = 0.5 * long(&line);
    let hem = o.arc(b.role(Role::Hem)[0], c0)?;
    let under = hit(&hem, Point::new(first.x + half, b.tip.y), Vec2::new(0.0, 1.0)).ok_or(NO_ROOM)?;
    let extra = Extra { cm: half, pivot: b.role(Role::Hem)[0] + under, open: w.get("more") };
    let made = slash(&o, &line, c0 + from, Some(extra), true)?;
    Ok(gathered(b, &made))
}

fn gathered(b: &Bust<'_>, made: &super::cuts::Slashed) -> Outcome {
    let mut out = slashed(b, made);
    out.say(GATHER_TO, long(&made.plain), Unit::Cm);
    out.say(GATHER_FROM, long(&made.wide), Unit::Cm);
    out.notes.push("The slash ends in a point: gather its wider edge to the length above and strengthen the end");
    out
}

/// The waist dart with everything in it, and its outer side fanned out and gathered to the length of the other.
fn waist(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let h = b.hem_dart()?;
    let o = b.open(h, b.role(Role::Centre)[0] + 0.1)?;
    let [inner, outer] = [o.mouth()[1], o.mouth()[0]];
    let (count, by) = (w.count("cuts"), w.get("more"));
    let ([s0, s1], [_, _]) = (b.role(Role::Side), b.role(Role::Hem));
    let leg = straight(b.tip, outer);
    let (side, whole) = (o.arc(s0, s1)?, long(&leg));
    let share = |k: usize| k as f64 / (count + 1) as f64;
    // From strip to strip downward, each about its place on the side seam.
    let mut ways = vec![Affine::IDENTITY];
    for k in 1..=count {
        let (on, pivot) = (at(&leg, whole * share(k)).ok_or(NO_ROOM)?, at(&side, long(&side) * share(k)).ok_or(NO_ROOM)?);
        let turn = wedge(on, pivot, outer - b.tip, by).ok_or("The side of the dart can't be opened that far")?;
        ways.push(ways.last().copied().unwrap_or(Affine::IDENTITY) * turn);
    }
    let strips = |line: &Line| -> Res<Vec<Line>> {
        let l = long(line);
        let one = |(k, m): (usize, &Affine)| part(line, l * share(k), l * share(k + 1)).map(|p| p.turned(*m)).ok_or_else(|| NO_ROOM.to_owned());
        ways.iter().enumerate().map(one).collect()
    };
    let last = ways.last().copied().unwrap_or(Affine::IDENTITY);
    let (sides, legs) = (strips(&side)?, strips(&leg)?);
    let gathers = bridged(&legs, 9.0);
    // Around: the centre, neck and armhole stay, the side is kept as long as it is.
    let mut bits = o.bits(h, s0, Affine::IDENTITY, Join::On)?;
    let n = sides.len();
    bits.extend(sides.iter().enumerate().map(|(k, l)| Bit::new(l.clone(), if k + 1 == n { Join::On } else { Join::Kept })));
    bits.extend(o.bits(s1, h, last, Join::On)?);
    bits.push(Bit::new(backwards(&gathers), Join::On));
    bits.push(Bit::new(straight(b.tip, inner), Join::On));
    // The parts between the cuts; the first one holds everything else.
    let mut moves: Moves = vec![];
    let rest = o.arc(h, s0)?;
    let hem = o.arc(s1, h)?;
    let l = long(&side);
    for (k, m) in ways.iter().enumerate() {
        let (a, z) =
            (part(&side, l * share(k), l * share(k + 1)).ok_or(NO_ROOM)?, part(&leg, whole * share(k), whole * share(k + 1)).ok_or(NO_ROOM)?);
        let r = match (k == 0, k == count) {
            (true, _) => region(&[&rest, &a, &backwards(&z)]),
            (_, true) => region(&[&a, &hem, &backwards(&z)]),
            _ => region(&[&a, &backwards(&z)]),
        };
        moves.extend(o.flat.refined(&r, *m));
    }
    let mut out = Outcome::default();
    let new = outline(&bits, REACH);
    let mut change = b.change(&new, &moves);
    change.notches = vec![b.point_on_page(b.tip.lerp(inner, 0.02)), b.point_on_page(b.tip.lerp(inner, 0.98))];
    change.notches.clear();
    out.changes.push(change);
    out.say(GATHER_TO, b.tip.distance(inner), Unit::Cm);
    out.say(GATHER_FROM, long(&gathers), Unit::Cm);
    out.say("Side seam before and after", b.long(Role::Side), Unit::Cm);
    out.notes.push("Gather the outer side of the waist dart to the length above and sew it to the inner side");
    Ok(out)
}

/// A line drawn on the front as it lies on the open one, and whether its end is on the edge as well.
fn drawn(o: &Open<'_>, line: &Line) -> Option<(Line, [bool; 2])> {
    let mut parts: Vec<(f64, Line)> = vec![];
    for (region, by) in &o.flat.parts {
        for l in on_cloth(line, region) {
            let mid = at(&l, 0.5 * long(&l))?;
            parts.push((far_along(line, mid), l.turned(*by)));
        }
    }
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts = parts.into_iter().map(|p| p.1).filter(|l| long(l) > 0.05);
    let mut all = parts.next()?;
    for l in parts {
        let gap = start(&l) - end(&all);
        if gap.hypot() > 2.0 {
            return None;
        }
        all = chain(&[&crate::lay_on::run::pulled(&all, gap * 0.5), &pulled_at_start(&l, gap * -0.5)]);
    }
    let on = |p: Point| o.flat.edge.nearest(p).filter(|n| n.distance < NEAR).map(|n| n.p);
    let (a, z) = (on(start(&all)), on(end(&all)));
    if let Some(p) = a {
        all = pulled_at_start(&all, p - start(&all));
    }
    if let Some(p) = z {
        all = crate::lay_on::run::pulled(&all, p - end(&all));
    }
    Some((all, [a.is_some(), z.is_some()]))
}

/// The darts in a line that somebody drew: a seam, or a slash when it ends in the piece.
fn own(w: &Work<'_>, clicked: &Line) -> Res<Outcome> {
    let (c, _) = w.taken(0).ok_or(NO_ROOM)?;
    let mut t = crate::book::shape::torso::Torso::at_page(w, c)?;
    t.base = crate::book::darts::shared::Base::new(w, c.piece, std::slice::from_ref(clicked))?;
    let b = Bust::read(t)?;
    let line = clicked.turned(b.t.to);
    let hold = b.role(Role::Centre)[0] + 0.1;
    let mut places = vec![b.shoulder_dart()];
    places.extend(b.hem_dart().ok());
    places.extend(b.darts(Role::Armhole).iter().chain(&b.darts(Role::Side)).map(|d| d.0));
    let found = places.into_iter().find_map(|p| {
        let o = b.open(p, hold).ok()?;
        let (l, ends) = drawn(&o, &line)?;
        // The opening and the bust point have to be on the same side.
        let clear = o.mouth().iter().all(|m| crossings(&l, &straight(*m, b.tip)).is_empty());
        clear.then_some((o, l, ends))
    });
    let (o, l, ends) = found.ok_or("The line has to run over the front beside the bust point, from its edge on")?;
    let l = if ends[0] { l } else { backwards(&l) };
    let mut out = match ends {
        [true, true] => {
            let (from, to) = (o.place(start(&l)), o.place(end(&l)));
            let q = far_along(&l, b.tip);
            let whole = long(&l);
            let reach = w.get("reach");
            let notches = [(q - reach).max(0.02 * whole), (q + reach).min(0.98 * whole)];
            let extra = (w.get("more") > 0.0).then(|| Extra { cm: q + 0.6 * (notches[1] - q), pivot: b.notch(), open: w.get("more") });
            let above = o.flat.along(b.notch(), false);
            // Extra width turns about the notch at the armhole when that is on the wider side.
            let on_wide =
                above <= o.flat.along(from, true).min(o.flat.along(to, true)) || above >= o.flat.along(from, false).max(o.flat.along(to, false));
            let side_end = o.flat.along(from, false) > o.flat.along(to, true);
            let extra = extra.filter(|_| on_wide).map(|e| Extra { cm: if side_end { e.cm } else { q - 0.6 * (q - notches[0]) }, ..e });
            let widths = Widths { at: vec![(q, 1.0)], extra, notches };
            let names = crate::book::darts::shared::names(&[
                plain(&o, &Course { line: &l, from, to }, Affine::IDENTITY)?.0,
                wide(&o, &Course { line: &l, from, to }, &widths, false)?.outline,
            ]);
            let name = |i: usize| names.get(i).map_or("Teil", String::as_str);
            seam(&b, &o, &Course { line: &l, from, to }, &widths, (&Halves { plain: name(0), wide: name(1) }, false))?
        }
        [false, false] => return Err("One end of the line has to lie on the edge of the front".into()),
        _ => gathered(&b, &slash(&o, &l, o.place(start(&l)), None, stays_right(&b, &o, &l))?),
    };
    noted(&mut out, &b);
    Ok(out)
}

/// Is the lower end of the centre to the right of a slash?
fn stays_right(b: &Bust<'_>, o: &Open<'_>, line: &Line) -> bool {
    // To the right lies the edge from the opening on to the line.
    o.flat.along(b.role(Role::Centre)[0], false) < o.flat.along(o.place(start(line)), true)
}

/// A mark on the page.
pub fn marked(b: &Bust<'_>, line: &Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line: b.on_page(line), name, look }
}
