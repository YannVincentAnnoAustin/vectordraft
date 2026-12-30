//! Where the measures of each form start, and what is allowed.

use super::Key;

/// A measure of a form: where it starts, and what is allowed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub key: Key,
    pub start: f64,
    pub range: (f64, f64),
}

const fn m(key: Key, start: f64, from: f64, to: f64) -> Measure {
    Measure { key, start, range: (from, to) }
}

const PAD: [Measure; 8] = [
    m(Key::Loosen, 0.0, 0.0, 3.0),
    m(Key::Deepen, 0.0, 0.0, 4.0),
    m(Key::Widen, 0.33, 0.25, 0.5),
    m(Key::Share, 0.6, 0.0, 1.0),
    m(Key::Raise, 0.0, 0.0, 2.0),
    m(Key::Spread, 0.0, 0.0, 3.0),
    LESS_BACK,
    WIDEN_HEM,
];
const LESS_BACK: Measure = m(Key::LessBack, 0.0, 0.0, 2.0);
const WIDEN_HEM: Measure = m(Key::WidenHem, 0.0, 0.0, 6.0);

const fn joined<const N: usize, const K: usize, const M: usize>(own: [Measure; N], shared: [Measure; K]) -> [Measure; M] {
    let mut out = [PAD[0]; M];
    let mut i = 0;
    while i < M {
        out[i] = if i < N { own[i] } else { shared[i - N] };
        i += 1;
    }
    out
}

/// `own` measures and then those of the armhole; `loosened` starts it deeper, looser and with a pad.
const fn with_pad<const N: usize, const M: usize>(own: [Measure; N], loosened: bool) -> [Measure; M] {
    let mut pad = PAD;
    let starts = [1.0, 2.0, 0.33, 0.6, 1.0, 0.5, 0.0, 0.0];
    let mut k = 0;
    while loosened && k < PAD.len() {
        pad[k].start = starts[k];
        k += 1;
    }
    joined(own, pad)
}

const GAP: Measure = m(Key::Gap, 0.75, 0.0, 4.0);
const SEAM: Measure = m(Key::Seam, 1.0, 0.0, 1.0);
const INSET: Measure = m(Key::Inset, 0.75, 0.0, 2.0);

pub(super) const RAGLAN: [Measure; 17] = with_pad(
    [
        GAP,
        m(Key::Line, 0.0, 0.0, 2.0),
        m(Key::Neck, 3.0, 1.0, 8.0),
        m(Key::BackMore, 0.0, -4.0, 4.0),
        m(Key::PartFront, 0.33, 0.1, 0.8),
        m(Key::PartBack, 0.5, 0.1, 0.8),
        m(Key::Bow, 1.25, 0.0, 3.0),
        m(Key::Divide, 0.0, 0.0, 30.0),
        SEAM,
    ],
    false,
);
pub(super) const LOOSE_RAGLAN: [Measure; 12] =
    with_pad([m(Key::Gap, 1.0, 0.0, 4.0), m(Key::Neck, 3.0, 1.0, 8.0), m(Key::Bow, 1.25, 0.0, 3.0), SEAM], true);
pub(super) const HALF_RAGLAN: [Measure; 12] = with_pad([GAP, m(Key::Shoulder, 0.5, 0.05, 0.9), m(Key::Bow, 0.75, 0.0, 3.0), SEAM], false);
pub(super) const YOKE_SLEEVE: [Measure; 14] = with_pad(
    [GAP, m(Key::Line, 0.0, 0.0, 1.0), m(Key::Yoke, 5.0, 2.0, 10.0), INSET, m(Key::YokeBack, 11.0, 4.0, 20.0), m(Key::Behind, 4.0, 0.0, 10.0)],
    false,
);
pub(super) const PRINCESS: [Measure; 14] = with_pad(
    [GAP, m(Key::Above, 6.0, 0.0, 12.0), INSET, m(Key::Panel, 13.0, 4.0, 20.0), m(Key::PanelHem, 11.0, 2.0, 20.0), m(Key::Waist, 0.0, 0.0, 5.0)],
    false,
);
pub(super) const CROSS_SEAM: [Measure; 16] = with_pad(
    [
        GAP,
        m(Key::From, 8.5, 2.0, 20.0),
        m(Key::Bow, 0.75, 0.0, 2.0),
        m(Key::Above, 4.0, 0.0, 10.0),
        INSET,
        SEAM,
        m(Key::Pleat, 0.0, 0.0, 14.0),
        m(Key::PleatHem, 0.0, 0.0, 14.0),
    ],
    false,
);
const fn yokes(front: f64) -> [Measure; 16] {
    with_pad(
        [
            GAP,
            m(Key::Yoke, front, 4.0, 24.0),
            m(Key::YokeBack, 10.0, 4.0, 24.0),
            m(Key::From, 1.0, 0.0, 16.0),
            SEAM,
            m(Key::Pleat, 0.0, 0.0, 14.0),
            m(Key::PleatHem, 0.0, 0.0, 14.0),
            m(Key::Gather, 0.0, 0.0, 8.0),
        ],
        false,
    )
}
pub(super) const POINTED_YOKE: [Measure; 16] = yokes(18.5);
pub(super) const ROUND_YOKE: [Measure; 16] = yokes(13.0);

const fn kimono<const N: usize, const M: usize>(own: [Measure; N]) -> [Measure; M] {
    let shared = [
        m(Key::Gap, -1.0, -3.0, 3.0),
        m(Key::Corner, 1.0, 0.0, 2.0),
        m(Key::Lean, 2.0, 0.0, 4.0),
        m(Key::Loosen, 1.0, 0.0, 3.0),
        m(Key::Deepen, 2.0, 0.0, 5.0),
        m(Key::Widen, 0.33, 0.25, 0.5),
        m(Key::Share, 0.6, 0.5, 0.67),
        m(Key::Raise, 0.0, 0.0, 2.0),
        m(Key::Spread, 0.0, 0.0, 3.0),
        LESS_BACK,
        WIDEN_HEM,
    ];
    joined(own, shared)
}

pub(super) const KITE: [Measure; 13] = kimono([m(Key::Side, 12.0, 8.0, 16.0), m(Key::Under, 16.0, 12.0, 21.0)]);
pub(super) const UNDERARM: [Measure; 13] = kimono([m(Key::Side, 10.0, 8.0, 16.0), m(Key::Narrow, 0.5, 0.0, 1.5)]);
pub(super) const SIDE_PANEL: [Measure; 13] = kimono([m(Key::Under, 10.0, 6.0, 18.0), m(Key::Wider, 0.0, 0.0, 2.0)]);
pub(super) const SEAM_TO_CORNER: [Measure; 14] = kimono([m(Key::Along, 4.0, 0.5, 10.0), m(Key::Bow, 0.0, 0.0, 2.0), SEAM]);

const fn loose<const N: usize, const M: usize>(own: [Measure; N], short: f64, apart: f64, loosen: f64, deepen: f64) -> [Measure; M] {
    let shared = [
        m(Key::Short, short, 0.0, 3.0),
        m(Key::Apart, apart, 0.5, 3.0),
        SEAM,
        m(Key::Loosen, loosen, 0.0, 3.0),
        m(Key::Deepen, deepen, 0.0, 9.0),
        m(Key::Widen, 0.4, 0.25, 0.5),
        m(Key::Share, 0.6, 0.5, 0.67),
        m(Key::Raise, 0.0, 0.0, 2.0),
        m(Key::Spread, loosen, 0.0, 3.0),
        LESS_BACK,
        WIDEN_HEM,
    ];
    joined(own, shared)
}

pub(super) const LOOSE_YOKE: [Measure; 16] = loose(
    [
        m(Key::Line, 0.0, 0.0, 1.0),
        m(Key::Neck, 4.0, 1.0, 8.0),
        m(Key::BackMore, 0.0, -4.0, 4.0),
        m(Key::Inset, 0.0, -1.5, 3.0),
        m(Key::Lower, 0.0, 0.0, 6.0),
    ],
    1.0,
    1.0,
    1.0,
    3.0,
);
pub(super) const LOOSE_INSIDE: [Measure; 14] =
    loose([m(Key::From, 2.0, 0.0, 5.0), m(Key::Inset, 1.5, 0.0, 5.0), m(Key::Lower, 0.0, 0.0, 6.0)], 1.5, 1.5, 2.0, 6.0);
pub(super) const LOOSE_OUTSIDE: [Measure; 14] =
    loose([m(Key::From, 3.5, 0.0, 6.0), m(Key::Inset, -1.25, -3.0, 0.0), m(Key::Lower, 3.0, 0.0, 8.0)], 2.0, 2.5, 2.5, 8.0);
pub(super) const SQUARE: [Measure; 14] = [
    m(Key::Short, 0.5, -1.5, 1.0),
    m(Key::From, 1.0, 0.0, 2.0),
    m(Key::Inset, 1.0, 0.0, 2.5),
    m(Key::Lift, 4.0, 0.0, 8.0),
    SEAM,
    m(Key::Loosen, 1.5, 0.0, 2.5),
    m(Key::Deepen, 6.0, 3.0, 8.0),
    m(Key::Widen, 0.25, 0.25, 0.5),
    m(Key::Share, 0.67, 0.67, 1.0),
    m(Key::Raise, 0.0, 0.0, 2.0),
    m(Key::Spread, 0.0, 0.0, 3.0),
    m(Key::High, 0.0, 0.0, 1.0),
    LESS_BACK,
    WIDEN_HEM,
];

const fn bat<const N: usize, const M: usize>(own: [Measure; N], [short, apart, loosen, deepen]: [f64; 4], start: f64, round: f64) -> [Measure; M] {
    let shared = [
        m(Key::Short, short, 0.0, 3.0),
        m(Key::Apart, apart, 3.0, 6.0),
        m(Key::Start, start, 8.0, 45.0),
        m(Key::Round, round, 3.0, 40.0),
        m(Key::Loosen, loosen, 0.0, 3.0),
        m(Key::Deepen, deepen, 3.0, 25.0),
        m(Key::Widen, 0.25, 0.0, 0.5),
        m(Key::WidenHem, 0.0, 0.0, 6.0),
        m(Key::Raise, 0.0, 0.0, 2.0),
        LESS_BACK,
    ];
    joined(own, shared)
}

pub(super) const BAT: [Measure; 10] = bat([], [1.0, 3.0, 1.0, 8.0], 16.0, 10.0);
pub(super) const WIDE_BAT: [Measure; 10] = {
    let mut all = bat([], [1.0, 4.0, 2.0, 8.0], 16.0, 14.0);
    all[6].start = 0.5;
    all[7].start = 2.0;
    all
};
pub(super) const DEEP_BAT: [Measure; 10] = {
    let mut all = bat([], [2.0, 4.5, 3.0, 12.0], 34.0, 30.0);
    all[6].start = 0.1;
    all
};
pub(super) const BAT_RAGLAN: [Measure; 16] = bat(
    [
        m(Key::Neck, 3.0, 1.0, 8.0),
        m(Key::Bow, 1.0, 0.0, 3.0),
        m(Key::Above, 9.0, 2.0, 20.0),
        m(Key::Turn, 10.0, 4.0, 16.0),
        m(Key::Over, 2.5, 0.0, 4.0),
        SEAM,
    ],
    [1.0, 3.0, 1.0, 8.0],
    16.0,
    10.0,
);
pub(super) const DRAWN_BAT: [Measure; 10] = [
    m(Key::Length, 70.0, 20.0, 90.0),
    m(Key::Hem, 12.0, 6.0, 22.0),
    m(Key::Raise, 0.5, 0.0, 1.0),
    m(Key::Deepen, 8.0, 3.0, 25.0),
    m(Key::Widen, 0.33, 0.0, 0.5),
    m(Key::Start, 16.0, 8.0, 45.0),
    m(Key::Round, 14.0, 3.0, 40.0),
    m(Key::FrontNeck, 0.25, 0.0, 1.5),
    WIDEN_HEM,
    m(Key::Straight, 0.0, 0.0, 1.0),
];
pub(super) const FOLD_BAT: [Measure; 6] = [
    m(Key::Length, 68.0, 40.0, 90.0),
    m(Key::Hem, 9.5, 7.0, 16.0),
    m(Key::Raise, 0.5, 0.0, 1.0),
    m(Key::Start, 16.0, 8.0, 30.0),
    m(Key::WidenHem, 0.0, 0.0, 6.0),
    m(Key::FrontNeck, 0.25, 0.0, 1.5),
];
pub(super) const TULIP: [Measure; 3] = [m(Key::Above, 7.0, 0.0, 12.0), m(Key::Cross, 6.0, 1.0, 15.0), m(Key::Join, 0.0, 0.0, 1.0)];
pub(super) const CUFF: [Measure; 3] = [m(Key::Middle, 7.5, 2.0, 15.0), m(Key::Ends, 4.0, 2.0, 12.0), m(Key::Lap, 1.5, 0.0, 4.0)];

pub(super) const RAGLAN_TO_CENTRE: [Measure; 13] =
    with_pad([GAP, m(Key::Neck, 3.0, 1.0, 8.0), m(Key::Centre, 7.0, 3.0, 14.0), m(Key::Bow, 1.25, 0.0, 3.0), SEAM], false);
pub(super) const PLEAT_RAGLAN: [Measure; 17] = with_pad(
    [
        GAP,
        m(Key::Neck, 3.0, 1.0, 8.0),
        m(Key::BackMore, -0.5, -4.0, 4.0),
        m(Key::Bow, 1.25, 0.0, 3.0),
        m(Key::Length, 23.0, 15.0, 45.0),
        m(Key::Extend, 4.0, 0.0, 12.0),
        m(Key::Tip, 13.0, 4.0, 30.0),
        m(Key::Open, 5.0, 0.0, 10.0),
        m(Key::OpenAbove, 6.0, 1.0, 20.0),
    ],
    false,
);
pub(super) const FLOATING_YOKE: [Measure; 13] = with_pad(
    [GAP, m(Key::Edge, 1.5, 0.5, 10.0), m(Key::Yoke, 17.0, 6.0, 30.0), m(Key::YokeBack, 16.0, 4.0, 30.0), m(Key::Seam, 0.0, 0.0, 1.0)],
    false,
);
pub(super) const SQUARE_KIMONO: [Measure; 15] = {
    let mut all = kimono([m(Key::From, 2.0, 0.0, 6.0), m(Key::Reach, 4.0, 0.0, 10.0), m(Key::ReachBack, 6.0, 0.0, 12.0), SEAM]);
    all[8].start = 3.0;
    all[9].start = 0.5;
    all
};
pub(super) const HALF_KIMONO: [Measure; 9] = [
    m(Key::On, 0.0, 0.0, 1.0),
    m(Key::Gap, -1.5, -3.0, 3.0),
    m(Key::Side, 12.5, 8.0, 16.0),
    m(Key::Under, 15.5, 12.0, 21.0),
    m(Key::Corner, 1.0, 0.0, 2.0),
    m(Key::Lean, 2.0, 0.0, 4.0),
    m(Key::Loosen, 1.0, 0.0, 3.0),
    m(Key::Raise, 0.0, 0.0, 2.0),
    m(Key::Spread, 0.0, 0.0, 3.0),
];
pub(super) const LOOSE_YOKES: [Measure; 19] = [
    m(Key::Form, 0.0, 0.0, 2.0),
    m(Key::Yoke, 14.0, 2.0, 26.0),
    m(Key::YokeBack, 19.0, 2.0, 28.0),
    m(Key::From, 1.0, 0.0, 6.0),
    m(Key::Meets, 9.0, 3.0, 14.0),
    INSET,
    m(Key::Folds, 0.0, 0.0, 10.0),
    m(Key::Slim, 0.0, 0.0, 3.0),
    SEAM,
    m(Key::Short, 0.5, 0.0, 3.0),
    m(Key::Apart, 1.0, 0.5, 3.0),
    m(Key::Loosen, 1.0, 0.0, 3.0),
    m(Key::Deepen, 4.0, 2.0, 9.0),
    m(Key::Widen, 0.5, 0.25, 0.5),
    m(Key::WidenHem, 2.0, 0.0, 6.0),
    m(Key::Share, 0.6, 0.5, 0.67),
    m(Key::Raise, 0.0, 0.0, 2.0),
    m(Key::Spread, 1.0, 0.0, 3.0),
    LESS_BACK,
];
pub(super) const SQUARE_BAT: [Measure; 12] = [
    m(Key::From, 4.0, 0.0, 8.0),
    m(Key::Reach, 14.0, 4.0, 20.0),
    m(Key::ReachBack, 16.0, 4.0, 22.0),
    SEAM,
    m(Key::Short, 2.0, 0.0, 3.0),
    m(Key::Apart, 5.0, 3.0, 6.0),
    m(Key::Loosen, 2.0, 0.0, 3.0),
    m(Key::Deepen, 8.0, 3.0, 25.0),
    m(Key::Widen, 0.5, 0.0, 0.5),
    m(Key::WidenHem, 4.0, 0.0, 6.0),
    m(Key::Raise, 0.0, 0.0, 2.0),
    LESS_BACK,
];
pub(super) const BUST_BAT: [Measure; 13] =
    joined([m(Key::Bust, 27.0, 15.0, 40.0), m(Key::BustOut, 10.0, 5.0, 16.0), m(Key::Fuller, 2.0, 0.5, 5.0)], DRAWN_BAT);
