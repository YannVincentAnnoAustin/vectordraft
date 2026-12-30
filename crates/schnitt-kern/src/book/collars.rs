//! Collars and hoods, from [`crate::collar`].

use kurbo::Affine;

use super::clicks::within;
use super::{Ask, Change, Drawn, Entry, Field, Group, Inner, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::collar::{self, Changed, CollarError, Half, Mark, Settings, Tick, What, collar};
use crate::shape::Line;

pub(in crate::book) mod bent;
mod lapels;
mod more;

/// What a collar says that needs more of the shoulder than there is.
const SHORT: &str = "The shoulder is too short for this collar";

pub(super) fn group() -> Group {
    let kinds = collar::Kind::ALL.into_iter().map(kind).chain(more::kinds()).chain(lapels::kinds());
    Group { key: "collar", label: "Collars and Hoods", kinds: kinds.collect(), run }
}

fn kind(k: collar::Kind) -> Kind {
    let (label, chapter, about) = named(k);
    let ticks: Vec<&'static str> = k.ticks().iter().map(|(t, _)| t.key()).collect();
    let measure = |e: &collar::Entry| {
        let (least, most) = e.field.range();
        let unit = if e.field == collar::Field::Angle { Unit::Degrees } else { Unit::Cm };
        let f = Field {
            key: e.field.key(),
            label: measure_name(e.field),
            entry: Entry::Number { unit, start: e.value, least, most },
            with: None,
            starts: None,
        };
        match e.part.map(Tick::key).filter(|t| ticks.contains(t)) {
            Some(tick) => f.with(tick, 1),
            None => f,
        }
    };
    let tick = |(t, on): &(Tick, bool)| Field::tick(t.key(), tick_name(*t), *on);
    let fields = k.ticks().iter().map(tick).chain(k.fields().iter().map(measure)).collect();
    let asks = vec![Ask::one(Pick::Seam, "Neck of the front"), Ask::one(Pick::Seam, "Neck of the back")];
    lapels::with_cuts(more::with_forms(Kind { key: k.key(), label, chapter, about, asks, fields }))
}

fn named(k: collar::Kind) -> (&'static str, &'static str, &'static str) {
    use collar::Kind as K;
    let (stand, shirt, flat, laid, lapel, on, hood) = (
        "Standing Collars",
        "Shirt Collars",
        "Collars from the Neck's Length",
        "Collars Drawn on the Front",
        "Collars with Lapels",
        "Collars Cut in One",
        "Hoods",
    );
    match k {
        K::StandClose => ("Close Stand Collar", stand, "A standing collar that leans to the neck."),
        K::StandStraight => ("Straight Stand Collar", stand, "A standing collar that stands nearly straight up."),
        K::Chalice => ("Chalice Collar", stand, "A standing collar that leans away from the neck."),
        K::Shirt => ("Shirt Collar in One Piece", shirt, "Stand and collar are cut in one piece."),
        K::ShirtStand => ("Shirt Collar with Stand", shirt, "The collar is sewn to a stand of its own."),
        K::Convertible => ("Convertible Collar", flat, "It falls over and is worn closed or open."),
        K::Round => ("Round Flat Collar", flat, "Round and lying flat, from the length of the neck."),
        K::OneSided => ("One-Sided Collar", flat, "It closes at one shoulder and is drawn as a whole."),
        K::LayDown => ("Turn-Down Collar", laid, "It falls over; the back is laid on at the shoulder."),
        K::RoundLaid => ("Round Collar Drawn on the Front", laid, "Round and lying flat, as wide everywhere as you say."),
        K::Trim => ("Square Trimming Collar", laid, "It lies flat like a yoke, square in front and behind."),
        K::LongPoint => ("Collar with Long Points", laid, "Narrow, along a deep neckline to long points."),
        K::Sailor => ("Sailor Collar", laid, "A square plate behind, open in a deep point in front."),
        K::Roof => ("Wide Collar Away from the Neck", laid, "It begins on the shoulder and lies far from the neck."),
        K::Lapel => ("Classic Lapel Collar", lapel, "Collar and lapel; the lapel falls or points up."),
        K::LapelStand => ("Lapel with Standing Collar Behind", lapel, "A lapel in front and a standing collar behind."),
        K::WideLapel => ("Wide Lapel Collar", lapel, "A broad collar with a broad lapel."),
        K::HollowLapel => ("Wide Lapel Folding in a Curve", lapel, "The same, folding along a curve."),
        K::Shawl => ("Shawl Collar", on, "In one piece with the front, falling over from the button to the back."),
        K::Cascade => ("Cascade Collar", on, "A shawl collar so wide that it hangs in folds."),
        K::CutOn => ("Stand Collar Cut in One", on, "Standing, cut in one with front and back."),
        K::CutOnFront => ("Stand Collar Cut in One with the Front", on, "Standing, cut in one with the front and sewn to the back."),
        K::Bolero => ("Bolero with Stand Collar", on, "A short open jacket with a standing collar cut in one with it."),
        K::HoodTwo => ("Hood in Two Parts", hood, "A hood with a seam over the head."),
        K::HoodThree => ("Hood in Three Parts", hood, "Two sides with a strip over the head."),
    }
}

fn measure_name(f: collar::Field) -> &'static str {
    use collar::Field as F;
    match f {
        F::Height => "Collar Height",
        F::Raise => "Raise the Seam at the Centre Back by",
        F::FrontRaise => "Raise the Seam in Front by",
        F::Stand => "Stand Height",
        F::Fall => "Collar Height",
        F::Front => "Collar's Front Edge",
        F::Point => "Move the Point Forward by",
        F::Overlap => "Overlap in Front",
        F::Round => "Rounded Corners",
        F::StandRound => "Rounded Corner of the Stand",
        F::Bow => "Curve of the Seam in Front",
        F::BackBow => "Curve of the Seam Behind",
        F::Wide => "Width at the Shoulder",
        F::Drop => "Front Corner Below the Neck",
        F::Across => "Front Corner Beside the Centre Front",
        F::FrontStand => "Stand Height in Front",
        F::Lap => "Back Laid Over the Shoulder by",
        F::Gap => "Back Laid Off the Shoulder by",
        F::Keep => "Shoulder That Stays",
        F::Chamfer => "Cut Off the Corner in Front by",
        F::BackWidth => "Half the Width Behind",
        F::Begin => "Begins Below the Neck",
        F::Hollow => "Curve of the Neckline",
        F::Gorge => "Collar Seam Below the Shoulder",
        F::Width => "Width",
        F::Down => "Measured This Far Down",
        F::Notch => "Lapel's Upper Edge",
        F::Angle => "Angle Between Lapel and Collar",
        F::Spring => "Longer Outer Edge by",
        F::Higher => "Higher Behind by",
        F::Top => "Upper Edge Goes On by",
        F::Open => "Open the Upper Edge by",
        F::Shorter => "Shorten the Piece by",
        F::HemRound => "Rounded Hem in Front",
        F::HoodHeight => "Height from Neck to Crown",
        F::Girth => "Width around the Face",
        F::Up => "Back of the Head Begins Above",
        F::Corner => "Curve off the Corner by",
        F::Strip => "Half the Width of the Strip",
        F::StripIn => "Strip Narrower at the Neck by",
        F::Wider => "Widen the Neck by",
        F::LowerFront => "Lower the Neck in Front by",
        F::LowerBack => "Lower the Neck Behind by",
        F::Past => "Neck Past the Centre Front",
        F::Roll => "Roll Allowance",
        F::FacingWidth => "Width of the Facing",
        F::FacingShoulder => "Facing on the Shoulder",
        F::BackFacing => "Facing at the Back Neck",
    }
}

fn tick_name(t: Tick) -> &'static str {
    match t {
        Tick::Upper => "Upper Collar of Its Own",
        Tick::Facing => "Facing",
        Tick::Peaked => "Lapel Points Up",
        Tick::Corner => "Corner at the Widest Place",
    }
}

fn name(what: What) -> &'static str {
    match what {
        What::Collar => "Kragen",
        What::UnderCollar => "Unterkragen",
        What::UpperCollar => "Oberkragen",
        What::Stand => "Kragensteg",
        What::FrontFacing => "Beleg vorne",
        What::BackFacing => "Beleg hinten",
        What::Hood => "Kapuze",
        What::HoodSide => "Kapuze Seite",
        What::HoodStrip => "Kapuze Mittelstreifen",
    }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    match plain(w) {
        Err(e) if bent::is_told(&e) => bent::run(w, plain).unwrap_or(Err(e)),
        Err(e) if in_the_way(w, &e) => Err(CollarError::DartInShoulder.to_string()),
        made => made,
    }
}

/// Is it a dart in the shoulder that leaves a collar no room? Then that says more than `error` does.
fn in_the_way(w: &Work<'_>, error: &str) -> bool {
    let of_room = [CollarError::NoRoom, CollarError::ShortShoulder, CollarError::NoFacing].map(|e| e.to_string());
    if !of_room.iter().any(|e| e == error) && error != NO_ROOM && error != SHORT {
        return false;
    }
    let dart = |k: usize| {
        let (t, given, neck) = w.seam(k)?;
        let half = collar::Half { piece: &given.piece, neck: t.seam };
        Some(collar::neck::Body::with_shoulder(half, 0.0, more::common::from_shoulder(given, &neck)).ok()?.has_shoulder_dart())
    };
    [0, 1].into_iter().any(|k| dart(k) == Some(true))
}

fn plain(w: &Work<'_>) -> Result<Outcome, String> {
    if let Some(made) = [more::run, lapels::run].into_iter().find_map(|f| f(w)) {
        return made;
    }
    let kind = collar::Kind::from_key(w.kind.key).ok_or(NO_ROOM)?;
    let (Some((front, before)), Some((back, behind))) = (w.taken(0), w.taken(1)) else { return Err(NO_ROOM.into()) };
    if front.piece == back.piece {
        return Err("Front and back must be two pieces".into());
    }
    let mut set = Settings::of(kind);
    for f in &w.kind.fields {
        if let Some(field) = collar::Field::from_key(f.key) {
            set.set(field, w.values.get(f));
        } else if let Some(tick) = Tick::from_key(f.key) {
            set.tick(tick, w.on(f.key));
        }
    }
    let half = |piece, neck| Half { piece, neck };
    let made = collar(half(&before.piece, front.seam), half(&behind.piece, back.seam), &set).map_err(|e| e.to_string())?;
    let mut out = Outcome::default();
    out.changes.extend(made.front.map(|c| change(front.piece, c)));
    out.changes.extend(made.back.map(|c| change(back.piece, c)));
    out.say("Half the neck, front", made.necks[0], Unit::Cm);
    out.say("Half the neck, back", made.necks[1], Unit::Cm);
    if let Some(seam) = made.parts.iter().find(|p| !matches!(p.what, What::FrontFacing | What::BackFacing)) {
        out.say("Collar seam with overlap", crate::measure::length(&seam.sewn), Unit::Cm);
    }
    // Drawn from lengths alone they lie at the origin: over the front they are seen.
    let to = if kind.is_on_front() { Affine::IDENTITY } else { above(&before.piece.outline, &made.parts) };
    out.parts = made.parts.into_iter().map(|p| part(p).turned(to)).collect();
    Ok(out)
}

/// From the origin to a place above the front.
fn above(front: &Line, parts: &[collar::Part]) -> Affine {
    use kurbo::Shape;
    let boxes = parts.iter().map(|p| p.outline.to_path().bounding_box()).reduce(|a, b| a.union(b)).unwrap_or_default();
    let on = front.to_path().bounding_box();
    Affine::translate((on.x0 - boxes.x0, on.y0 - boxes.y1 - 3.0))
}

fn drawn(line: Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line, name, look }
}

fn change(piece: usize, c: Changed) -> Change {
    let inner = c.piece.inner.into_iter().zip(c.from).map(|(line, from)| Inner { line, from, divided: false }).collect();
    let lines = c.roll.map(|l| drawn(l, "Kragenbruch", Look::Fold)).into_iter().collect();
    Change { piece, outline: Some(c.piece.outline), segments: c.segments, inner: Some(inner), lines, ..Change::default() }
}

fn part(p: collar::Part) -> Part {
    let mut out = Part::new(name(p.what), p.outline);
    out.lines.extend(p.roll.map(|l| drawn(l, "Kragenbruch", Look::Fold)));
    out.notches = p.notches.iter().map(|(_, at)| *at).collect();
    out.grain = Some((within(&out.outline), p.grain));
    (out.fold, out.count) = (p.fold, if p.fold { 1 } else { 2 });
    // The whole one-sided collar is no pair.
    if p.centre.is_none()
        && !p.notches.iter().any(|(m, _)| *m == Mark::CentreBack)
        && matches!(p.what, What::Collar | What::UnderCollar | What::UpperCollar)
    {
        out.count = 1;
    }
    out
}
