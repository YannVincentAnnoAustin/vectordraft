//! The measures of every kind of collar: what each begins with, and from where to where it usually is.

use super::{Entry, Field as F, Field, Kind, Tick as T, Tick};

const fn e(field: Field, value: f64, least: f64, most: f64) -> Entry {
    Entry { field, value, usual: (least, most), part: None }
}

const fn of(part: Tick, field: Field, value: f64, least: f64, most: f64) -> Entry {
    Entry { field, value, usual: (least, most), part: Some(part) }
}

/// The upper layer's extra width, where a collar has two that differ.
const ROLL: Entry = of(T::Upper, F::Roll, 0.5, 0.3, 0.7);
const PAST: Entry = e(F::Past, 0.0, 0.0, 3.0);
const FACING: Entry = of(T::Facing, F::FacingWidth, 7.0, 6.0, 8.0);
const FACING_SHOULDER: Entry = of(T::Facing, F::FacingShoulder, 3.0, 1.5, 4.0);
const HOOD: [Entry; 13] = [
    e(F::HoodHeight, 36.0, 33.0, 40.0),
    e(F::Girth, 60.0, 54.0, 68.0),
    e(F::Raise, 2.2, 1.9, 2.5),
    e(F::Drop, 3.2, 2.5, 3.8),
    e(F::Bow, 0.5, 0.3, 0.6),
    e(F::BackBow, 1.2, 1.0, 1.6),
    e(F::Up, 4.5, 3.8, 5.0),
    e(F::Corner, 6.3, 5.0, 7.6),
    e(F::Hollow, 0.3, 0.0, 0.5),
    e(F::Wider, 1.0, 0.0, 2.0),
    e(F::LowerFront, 1.3, 0.0, 2.0),
    e(F::LowerBack, 0.6, 0.0, 1.0),
    PAST,
];

/// The measures (cm) of `kind`, in the order they are asked for.
pub(super) fn fields(kind: Kind) -> &'static [Entry] {
    match kind {
        Kind::StandClose => {
            const {
                &[
                    e(F::Height, 3.0, 2.0, 5.0),
                    e(F::FrontRaise, 2.5, 0.0, 4.0),
                    e(F::Overlap, 0.0, 0.0, 2.5),
                    e(F::Round, 0.0, 0.0, 3.0),
                    e(F::Wider, 0.0, 0.0, 1.0),
                    e(F::LowerFront, 0.0, 0.0, 2.0),
                    e(F::LowerBack, 0.0, 0.0, 1.0),
                    PAST,
                ]
            }
        }
        Kind::StandStraight => {
            const {
                &[
                    e(F::Height, 4.0, 4.0, 6.0),
                    e(F::FrontRaise, 0.5, 0.0, 1.0),
                    e(F::Overlap, 0.0, 0.0, 2.5),
                    e(F::Round, 0.0, 0.0, 3.0),
                    e(F::Wider, 0.5, 0.0, 2.0),
                    e(F::LowerFront, 0.5, 0.0, 2.0),
                    e(F::LowerBack, 0.2, 0.0, 1.0),
                    PAST,
                ]
            }
        }
        Kind::Chalice => {
            const {
                &[
                    e(F::Height, 5.5, 4.0, 7.0),
                    e(F::Raise, 4.0, 2.0, 6.0),
                    e(F::Overlap, 0.0, 0.0, 2.5),
                    e(F::Round, 0.0, 0.0, 3.0),
                    e(F::Wider, 1.0, 0.0, 2.0),
                    e(F::LowerFront, 0.5, 0.0, 2.0),
                    e(F::LowerBack, 0.5, 0.0, 1.0),
                    PAST,
                ]
            }
        }
        Kind::Shirt => {
            const {
                &[
                    e(F::Stand, 3.0, 2.5, 3.5),
                    e(F::Fall, 4.0, 3.5, 4.5),
                    e(F::Raise, 1.8, 1.5, 2.0),
                    e(F::FrontRaise, 0.4, 0.3, 0.5),
                    e(F::Front, 7.0, 4.0, 8.0),
                    e(F::Point, 2.0, 0.0, 3.0),
                    e(F::Overlap, 1.5, 1.5, 2.0),
                    e(F::StandRound, 1.5, 0.0, 2.5),
                    e(F::Round, 0.0, 0.0, 4.0),
                    e(F::Wider, 0.0, 0.0, 1.0),
                    e(F::LowerFront, 0.0, 0.0, 1.0),
                    e(F::LowerBack, 0.0, 0.0, 0.5),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::ShirtStand => {
            const {
                &[
                    e(F::Stand, 3.0, 2.5, 4.0),
                    e(F::Fall, 4.5, 3.5, 5.0),
                    e(F::Raise, 3.0, 2.0, 5.0),
                    e(F::FrontRaise, 1.5, 1.0, 2.0),
                    e(F::Front, 6.0, 5.0, 10.0),
                    e(F::Point, 1.5, 0.0, 4.0),
                    e(F::Overlap, 1.5, 1.5, 2.0),
                    e(F::StandRound, 1.5, 0.0, 2.5),
                    e(F::Round, 0.0, 0.0, 4.0),
                    e(F::Wider, 0.0, 0.0, 1.0),
                    e(F::LowerFront, 0.0, 0.0, 1.0),
                    e(F::LowerBack, 0.0, 0.0, 0.5),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::Convertible => {
            const {
                &[
                    e(F::Stand, 2.5, 2.0, 3.0),
                    e(F::Fall, 5.0, 4.0, 6.0),
                    e(F::Raise, 2.5, 2.5, 9.0),
                    e(F::FrontRaise, 0.25, 0.2, 0.3),
                    e(F::Front, 9.0, 8.5, 9.5),
                    e(F::Point, 3.0, 0.0, 4.0),
                    e(F::Round, 0.0, 0.0, 5.0),
                    e(F::Wider, 0.0, 0.0, 1.0),
                    e(F::LowerFront, 0.0, 0.0, 1.0),
                    e(F::LowerBack, 0.0, 0.0, 0.5),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::Round => {
            const {
                &[
                    e(F::Fall, 5.0, 4.0, 7.0),
                    e(F::Raise, 12.0, 9.0, 13.0),
                    e(F::Bow, 3.0, 2.5, 3.5),
                    e(F::Front, 6.5, 4.0, 8.0),
                    e(F::Point, 0.0, -1.0, 2.0),
                    e(F::Round, 4.0, 0.0, 6.0),
                    e(F::Wider, 0.0, 0.0, 2.0),
                    e(F::LowerFront, 0.0, 0.0, 2.0),
                    e(F::LowerBack, 0.0, 0.0, 1.0),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::OneSided => {
            const {
                &[
                    e(F::Height, 8.5, 7.0, 10.0),
                    e(F::Raise, 5.0, 4.0, 7.0),
                    e(F::Bow, 1.2, 1.0, 1.5),
                    e(F::BackBow, 0.7, 0.5, 1.0),
                    e(F::Front, 12.0, 11.0, 13.0),
                    e(F::Point, 5.0, 0.0, 6.0),
                    e(F::Wider, 0.5, 0.0, 2.0),
                    e(F::LowerFront, 0.0, 0.0, 1.0),
                    e(F::LowerBack, 0.0, 0.0, 0.5),
                    ROLL,
                ]
            }
        }
        Kind::LayDown => {
            const {
                &[
                    e(F::Stand, 2.0, 1.5, 2.5),
                    e(F::Fall, 6.0, 4.0, 9.0),
                    e(F::Wide, 7.0, 5.0, 10.0),
                    e(F::Drop, 6.5, 3.0, 10.0),
                    e(F::Across, 4.5, 0.0, 9.0),
                    e(F::FrontStand, 0.0, 0.0, 0.5),
                    e(F::Lap, 0.7, 0.5, 1.0),
                    e(F::Round, 0.0, 0.0, 6.0),
                    e(F::Wider, 1.0, 0.0, 4.0),
                    e(F::LowerFront, 1.5, 0.0, 4.0),
                    e(F::LowerBack, 0.5, 0.0, 2.0),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::RoundLaid => {
            const {
                &[
                    e(F::Stand, 0.5, 0.0, 1.0),
                    e(F::Fall, 6.0, 4.0, 8.0),
                    e(F::Wide, 6.0, 4.0, 8.0),
                    e(F::Drop, 6.0, 4.0, 8.0),
                    e(F::Across, 2.0, 0.0, 4.0),
                    e(F::FrontStand, 0.0, 0.0, 0.5),
                    e(F::Lap, 1.0, 0.0, 2.0),
                    e(F::Round, 5.0, 0.0, 8.0),
                    e(F::Wider, 0.5, 0.0, 4.0),
                    e(F::LowerFront, 0.5, 0.0, 4.0),
                    e(F::LowerBack, 0.2, 0.0, 2.0),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::Trim => {
            const {
                &[
                    e(F::Drop, 14.0, 8.0, 20.0),
                    e(F::Across, 17.5, 10.0, 20.0),
                    e(F::Chamfer, 4.5, 0.0, 6.0),
                    e(F::Wide, 13.0, 8.0, 16.0),
                    e(F::Fall, 14.0, 8.0, 20.0),
                    e(F::BackWidth, 17.5, 10.0, 20.0),
                    e(F::Gap, 2.0, 1.0, 3.0),
                    e(F::Wider, 1.0, 0.0, 4.0),
                    e(F::LowerFront, 1.0, 0.0, 4.0),
                    e(F::LowerBack, 0.5, 0.0, 2.0),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::LongPoint => {
            const {
                &[
                    e(F::Stand, 1.5, 1.5, 2.0),
                    e(F::Fall, 5.0, 4.0, 7.0),
                    e(F::Wide, 6.5, 5.0, 8.0),
                    e(F::Drop, 3.8, 2.0, 8.0),
                    e(F::Across, 4.0, 2.0, 6.0),
                    e(F::FrontStand, 0.5, 0.0, 0.5),
                    e(F::Lap, 0.7, 0.5, 1.0),
                    e(F::Round, 0.0, 0.0, 3.0),
                    e(F::Begin, 14.0, 12.0, 16.0),
                    e(F::Hollow, 1.5, 0.0, 4.0),
                    e(F::Overlap, 1.5, 0.0, 2.0),
                    e(F::Wider, 5.0, 2.0, 6.0),
                    e(F::LowerBack, 2.5, 1.0, 3.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::Sailor => {
            const {
                &[
                    e(F::Stand, 2.0, 1.5, 2.0),
                    e(F::Fall, 14.0, 12.0, 16.0),
                    e(F::BackWidth, 17.0, 14.0, 20.0),
                    e(F::Wide, 13.0, 12.0, 14.0),
                    e(F::Across, 15.0, 14.0, 16.0),
                    e(F::Drop, -0.5, -2.0, 4.0),
                    e(F::Begin, 14.0, 12.0, 16.0),
                    e(F::Hollow, 0.5, 0.0, 2.0),
                    e(F::Overlap, 0.0, 0.0, 2.0),
                    e(F::Lap, 0.0, -1.0, 1.0),
                    e(F::Wider, 1.5, 1.0, 3.0),
                    e(F::LowerBack, 0.7, 0.5, 1.5),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::Roof => {
            const {
                &[
                    e(F::Stand, 2.0, 1.5, 2.0),
                    e(F::Fall, 11.0, 8.0, 14.0),
                    e(F::Wide, 12.0, 8.0, 14.0),
                    e(F::Drop, 11.3, 8.0, 14.0),
                    e(F::Across, 2.5, 0.0, 5.0),
                    e(F::FrontStand, 0.5, 0.0, 0.5),
                    e(F::Gap, 2.5, 2.0, 3.0),
                    e(F::Round, 0.0, 0.0, 5.0),
                    e(F::Keep, 2.0, 1.5, 4.0),
                    e(F::LowerFront, 3.0, 1.0, 6.0),
                    e(F::LowerBack, 3.0, 1.0, 6.0),
                    PAST,
                    ROLL,
                ]
            }
        }
        Kind::Lapel => {
            const {
                &[
                    e(F::Begin, 18.0, 5.0, 35.0),
                    e(F::Overlap, 2.0, 1.5, 8.0),
                    e(F::Wider, 1.0, 0.0, 1.5),
                    e(F::Stand, 2.0, 1.5, 2.5),
                    e(F::Fall, 4.0, 3.5, 5.5),
                    e(F::Spring, 0.5, 0.0, 1.5),
                    e(F::Width, 7.0, 6.0, 10.0),
                    e(F::Gorge, 5.0, 4.0, 10.0),
                    e(F::Notch, 3.5, 3.0, 5.0),
                    e(F::Front, 3.5, 3.0, 5.5),
                    e(F::Round, 0.0, 0.0, 3.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::LapelStand => {
            const {
                &[
                    e(F::Begin, 18.0, 5.0, 35.0),
                    e(F::Overlap, 2.0, 1.5, 2.0),
                    e(F::Wider, 1.0, 0.0, 1.5),
                    e(F::Stand, 1.5, 1.0, 2.0),
                    e(F::Height, 4.0, 3.0, 5.0),
                    e(F::Spring, 4.5, 4.0, 5.0),
                    e(F::Width, 6.5, 6.0, 8.0),
                    e(F::Gorge, 5.0, 4.0, 8.0),
                    e(F::Notch, 3.0, 2.0, 4.0),
                    e(F::Front, 3.0, 2.0, 4.0),
                    e(F::Round, 0.0, 0.0, 3.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::WideLapel => {
            const {
                &[
                    e(F::Begin, 26.0, 10.0, 35.0),
                    e(F::Overlap, 6.0, 1.5, 8.0),
                    e(F::Wider, 1.0, 1.0, 2.0),
                    e(F::LowerBack, 0.5, 0.5, 1.0),
                    e(F::Hollow, 0.5, 0.0, 1.0),
                    e(F::Stand, 2.0, 1.5, 2.5),
                    e(F::Fall, 7.0, 5.0, 9.0),
                    e(F::Wide, 8.0, 6.0, 10.0),
                    e(F::Lap, 0.7, 0.5, 1.0),
                    e(F::Gorge, 10.0, 8.0, 16.0),
                    e(F::Width, 11.5, 8.0, 14.0),
                    e(F::Down, 4.0, -2.0, 6.0),
                    e(F::Notch, 5.0, 3.0, 7.0),
                    e(F::Front, 5.0, 3.0, 9.0),
                    e(F::Angle, 50.0, 30.0, 70.0),
                    e(F::Round, 0.0, 0.0, 4.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::HollowLapel => {
            const {
                &[
                    e(F::Begin, 24.0, 10.0, 35.0),
                    e(F::Overlap, 2.0, 1.5, 8.0),
                    e(F::Wider, 1.5, 1.0, 2.0),
                    e(F::LowerBack, 0.7, 0.5, 1.0),
                    e(F::Hollow, 2.5, 1.5, 4.0),
                    e(F::Stand, 2.0, 1.5, 2.5),
                    e(F::Fall, 8.0, 5.0, 9.0),
                    e(F::Wide, 9.0, 6.0, 11.0),
                    e(F::Lap, 0.7, 0.5, 1.0),
                    e(F::Gorge, 14.0, 12.0, 18.0),
                    e(F::Width, 9.0, 7.0, 12.0),
                    e(F::Down, 3.0, -2.0, 6.0),
                    e(F::Notch, 4.0, 3.0, 7.0),
                    e(F::Front, 7.0, 3.0, 9.0),
                    e(F::Angle, 45.0, 30.0, 70.0),
                    e(F::Round, 0.0, 0.0, 4.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::Shawl => {
            const {
                &[
                    e(F::Begin, 15.0, 12.0, 17.0),
                    e(F::Overlap, 2.0, 1.5, 2.0),
                    e(F::Wider, 0.5, 0.0, 1.0),
                    e(F::LowerBack, 0.2, 0.0, 0.5),
                    e(F::Stand, 1.5, 1.5, 2.0),
                    e(F::Fall, 3.7, 3.5, 4.0),
                    e(F::Spring, 4.0, 3.0, 5.0),
                    e(F::Width, 5.0, 4.0, 9.0),
                    e(F::Down, 6.0, 0.0, 12.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::Cascade => {
            const {
                &[
                    e(F::Begin, 24.0, 15.0, 35.0),
                    e(F::Overlap, 2.0, 1.5, 2.0),
                    e(F::Wider, 1.0, 0.5, 1.5),
                    e(F::LowerBack, 0.5, 0.2, 0.7),
                    e(F::Stand, 0.0, 0.0, 1.0),
                    e(F::Fall, 9.0, 8.0, 10.0),
                    e(F::Spring, 3.0, 2.0, 5.0),
                    e(F::Width, 22.0, 15.0, 25.0),
                    e(F::Down, 11.0, 8.0, 14.0),
                    ROLL,
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::CutOn => {
            const {
                &[
                    e(F::Height, 4.0, 3.0, 5.0),
                    e(F::Higher, 1.5, 0.0, 2.0),
                    e(F::Top, 3.5, 3.0, 4.0),
                    e(F::Begin, 2.0, 0.0, 10.0),
                    e(F::Overlap, 1.5, 0.0, 2.0),
                    e(F::Round, 1.0, 0.0, 2.0),
                    e(F::Open, 0.0, 0.0, 1.0),
                    e(F::Wider, 1.0, 1.0, 1.5),
                    e(F::LowerBack, 0.5, 0.5, 0.7),
                    FACING,
                    FACING_SHOULDER,
                    of(T::Facing, F::BackFacing, 7.0, 6.0, 8.0),
                ]
            }
        }
        Kind::CutOnFront => {
            const {
                &[
                    e(F::Height, 4.0, 3.0, 5.0),
                    e(F::Top, 3.5, 3.0, 4.0),
                    e(F::Begin, 3.0, 0.0, 10.0),
                    e(F::Overlap, 1.5, 1.5, 2.0),
                    e(F::Spring, 0.5, 0.0, 1.0),
                    e(F::Open, 0.0, 0.0, 1.0),
                    e(F::Wider, 1.0, 1.0, 1.5),
                    e(F::LowerBack, 0.5, 0.5, 0.7),
                    FACING,
                    FACING_SHOULDER,
                ]
            }
        }
        Kind::Bolero => {
            const {
                &[
                    e(F::Height, 3.0, 2.0, 4.0),
                    e(F::Higher, 1.5, 0.0, 2.0),
                    e(F::Top, 3.5, 3.0, 4.0),
                    e(F::Begin, 14.0, 5.0, 20.0),
                    e(F::Shorter, 0.0, 0.0, 15.0),
                    e(F::HemRound, 14.0, 5.0, 20.0),
                    e(F::Round, 1.0, 0.0, 2.0),
                    e(F::Open, 0.0, 0.0, 1.4),
                    e(F::Wider, 1.0, 0.0, 1.5),
                    e(F::LowerBack, 0.5, 0.0, 1.0),
                    FACING,
                    FACING_SHOULDER,
                    of(T::Facing, F::BackFacing, 6.0, 5.0, 8.0),
                ]
            }
        }
        Kind::HoodTwo => &HOOD,
        Kind::HoodThree => {
            const {
                &[
                    HOOD[0],
                    HOOD[1],
                    HOOD[2],
                    HOOD[3],
                    HOOD[4],
                    HOOD[5],
                    HOOD[6],
                    HOOD[7],
                    HOOD[8],
                    HOOD[9],
                    HOOD[10],
                    HOOD[11],
                    HOOD[12],
                    e(F::Strip, 4.5, 3.8, 5.0),
                    e(F::StripIn, 1.3, 0.0, 1.5),
                ]
            }
        }
    }
}
