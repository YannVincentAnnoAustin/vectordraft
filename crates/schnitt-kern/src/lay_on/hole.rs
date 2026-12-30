//! The armhole made deeper, the shoulder raised for a pad or made wider or narrower, and the set-in sleeve
//! drawn to go with it.

use super::kind::{Key, Kind, Measures};
use super::run::{arrives, close, long, pulled, pulled_at_start};
use super::side::{Arm, Body, Sleeve, Torso, WholeSleeve, deepened, fitted};
use super::{SleeveError, lay_seam};
use crate::shape::{Line, Piece, crosses_itself};

/// What changes at an armhole (cm).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reshape {
    /// How far the armhole goes down, 0 to 9.
    pub deepen: f64,
    /// What the side goes out there and how far the sleeve goes down, both as a part of that: 0.25 to 0.5,
    /// and 0.5 to 0.67.
    pub widen: f64,
    pub share: f64,
    /// How far the end of the shoulder goes up, 0 to 2.
    pub raise: f64,
    /// How much longer the shoulder gets; less than 0 shortens it.
    pub shoulder: f64,
    /// What the side goes out at the hem; less than 0 takes it in. Between armhole and hem it moves by its share.
    pub hem: f64,
}

/// The parts of an edge, one after the other. Of front and back: the shoulder from the neck, the armhole down
/// to the notch and on to the underarm, the side, and the rest. Of a sleeve, from the middle of the hem over the
/// front: hem, seam, cap up to the notch and to the top, and down the back again.
#[derive(Clone, Debug, PartialEq)]
pub struct Edges(pub Vec<Line>);

impl Edges {
    pub fn outline(&self) -> Line {
        close(&self.0.iter().collect::<Vec<_>>())
    }

    /// The parts `from` to `to` together (cm).
    pub fn long(&self, from: usize, to: usize) -> f64 {
        self.0.iter().take(to + 1).skip(from).map(long).sum()
    }
}

/// Front, back and sleeve, if there is one, changed as `r` says. Without any change they come out as they are.
pub fn reshape([front, back]: [&Body; 2], sleeve: Option<&WholeSleeve>, r: &Reshape) -> Result<([Edges; 2], Option<Edges>), SleeveError> {
    // These two forms have the measures of an armhole in the two ranges that go together here.
    let mut m = Measures::new(if r.deepen < 3.0 { Kind::Raglan } else { Kind::LooseYoke });
    let set = [(Key::Deepen, r.deepen), (Key::Widen, r.widen), (Key::Share, r.share), (Key::Raise, r.raise), (Key::Loosen, 0.0), (Key::Spread, 0.0)];
    if !set.into_iter().all(|(key, v)| m.set(key, v)) {
        return Err(SleeveError::NoRoom);
    }
    let mut notes = vec![];
    let before = [Torso::of(front, &m, &mut notes)?, Torso::of(back, &m, &mut notes)?];
    let mut bodies = if r.deepen > 0.0 { deepened(before, &m)? } else { before };
    if r.hem != 0.0 {
        for b in &mut bodies {
            let low = b.low.clone();
            *b = b.deepen(0.0, 0.0, r.hem).ok_or(SleeveError::NoRoom)?;
            b.low = low;
        }
    }
    for b in &mut bodies {
        let whole = long(&b.shoulder);
        if whole + r.shoulder < 1.0 {
            return Err(SleeveError::NoRoom);
        }
        let by = arrives(&b.shoulder) * r.shoulder;
        b.shoulder = pulled(&b.shoulder, by);
        b.upper = pulled_at_start(&b.upper, by);
    }
    let sound = |e: Edges| if crosses_itself(&e.outline()) { Err(SleeveError::NoRoom) } else { Ok(e) };
    let edges = |b: &Torso| Edges([&b.shoulder, &b.upper, &b.low, &b.side, &b.rest].map(|l| l.turned(b.back)).to_vec());
    let made = [sound(edges(&bodies[0]))?, sound(edges(&bodies[1]))?];
    let Some(whole) = sleeve else { return Ok((made, None)) };
    let arms = Arm::pair(&Sleeve::Whole(*whole), &m)?;
    let [front, back] = if r.deepen > 0.0 { fitted(&arms, &bodies, &m)? } else { arms };
    // Both halves lie as they were drawn, the back one turned over.
    let half = |a: &Arm| Piece { outline: close(&[&a.upper, &a.hem, &a.under, &a.low, &a.cap]), inner: vec![] };
    let ends = |a: &Arm| super::Ends { start: super::run::start(&a.upper), end: super::run::end(&a.upper) };
    let laid = lay_seam(&half(&front), ends(&front), &half(&back), ends(&back), 0.0)?;
    let over = |l: &Line| crate::shape::backwards(&l.turned(laid.by));
    let parts = [front.hem, front.under, front.low, front.cap, over(&back.cap), over(&back.low), over(&back.under), over(&back.hem)];
    // Back to where the sleeve lies.
    let by = super::side::shown(whole).ok_or(SleeveError::SleeveMarks)?.inverse();
    Ok((made, Some(sound(Edges(parts.map(|l| l.turned(by)).to_vec()))?)))
}
