//! What a laid sleeve is made for: a dress and a coat need other widths and spaces, a short sleeve others than a
//! long one. The choice only decides where the values start; the first way starts as the sleeve always did.

use crate::book::Field;
use crate::lay_on::{Key, Kind};

type Ways = &'static [(&'static str, &'static str)];
type Starts = &'static [(Key, &'static [f64])];

const DRESS: (&str, &str) = ("dress", "Dress or Blouse");
const COAT: (&str, &str) = ("coat", "Jacket or Coat");
const LIGHT: (&str, &str) = ("light", "Jacket or Coat, a Little Loose");
const WIDE: (&str, &str) = ("wide", "Jacket or Coat, Very Loose");
const STAGES: Ways = &[DRESS, LIGHT, ("medium", "Jacket or Coat, Loose"), WIDE];

/// The label of the choice, its ways, and where the values start with each of them. Shares are in percent.
fn of(kind: Kind) -> Option<(&'static str, Ways, Starts)> {
    use Key as K;
    const FOR: &str = "Made for";
    const SHAPE: &str = "Shape";
    Some(match kind {
        Kind::LooseRaglan => (
            FOR,
            &[DRESS, LIGHT, WIDE],
            &[
                (K::Gap, &[1.0, 1.5, 3.5]),
                (K::Loosen, &[1.0, 1.0, 2.5]),
                (K::LessBack, &[0.0, 0.3, 1.0]),
                (K::Deepen, &[2.0, 2.0, 4.0]),
                (K::Widen, &[33.0, 50.0, 50.0]),
                (K::WidenHem, &[0.0, 0.5, 1.0]),
                (K::Raise, &[1.0, 0.75, 1.5]),
                (K::Spread, &[0.5, 0.5, 2.0]),
            ],
        ),
        Kind::HalfRaglan => (
            SHAPE,
            &[("half", "From the Middle of the Shoulder"), ("neck", "From beside the Neck, Sleeve in One Piece")],
            &[(K::Shoulder, &[50.0, 8.0]), (K::Seam, &[1.0, 0.0])],
        ),
        Kind::Princess => (FOR, &[DRESS, COAT], &[(K::Inset, &[0.75, 0.5]), (K::Waist, &[0.0, 2.0])]),
        Kind::YokeSleeve => (FOR, &[DRESS, COAT], &[(K::Yoke, &[5.0, 6.0]), (K::Inset, &[0.75, 0.5])]),
        Kind::CrossSeam => (FOR, &[DRESS, COAT], &[(K::From, &[8.5, 9.0]), (K::Bow, &[0.75, 0.5])]),
        Kind::RoundYoke => (
            SHAPE,
            &[("shoulder", "To the End of the Shoulder"), ("arm", "Deep, over the Upper Arm")],
            &[(K::From, &[1.0, 12.0]), (K::Yoke, &[13.0, 14.0]), (K::YokeBack, &[10.0, 15.0])],
        ),
        Kind::Kite => (
            FOR,
            &[
                DRESS,
                ("coat", "Jacket or Coat, Armhole as It Is"),
                ("deeper", "Jacket or Coat, Deeper Armhole"),
                ("deep", "Jacket or Coat, Very Deep Armhole"),
            ],
            &[
                (K::Side, &[12.0, 12.0, 10.0, 10.0]),
                (K::Under, &[16.0, 17.0, 15.0, 15.0]),
                (K::Gap, &[-1.0, -1.5, -1.5, -1.5]),
                (K::Loosen, &[1.0, 1.0, 1.25, 1.5]),
                (K::LessBack, &[0.0, 0.5, 0.5, 0.5]),
                (K::Spread, &[0.0, 0.0, 1.0, 1.5]),
                (K::Deepen, &[2.0, 0.0, 3.0, 5.0]),
                (K::Widen, &[33.0, 50.0, 50.0, 50.0]),
            ],
        ),
        Kind::Underarm => (
            FOR,
            &[DRESS, COAT],
            &[
                (K::Side, &[10.0, 9.0]),
                (K::Gap, &[-1.0, -1.5]),
                (K::LessBack, &[0.0, 0.5]),
                (K::Deepen, &[2.0, 3.0]),
                (K::Widen, &[33.0, 50.0]),
            ],
        ),
        Kind::SidePanel => (
            FOR,
            &[DRESS, COAT],
            &[
                (K::Under, &[10.0, 14.0]),
                (K::Wider, &[0.0, 0.75]),
                (K::Gap, &[-1.0, -1.5]),
                (K::LessBack, &[0.0, 0.5]),
                (K::Deepen, &[2.0, 3.0]),
                (K::Widen, &[33.0, 50.0]),
            ],
        ),
        Kind::SeamToCorner => (
            FOR,
            &[DRESS, COAT],
            &[(K::Gap, &[-1.0, -1.5]), (K::LessBack, &[0.0, 0.5]), (K::Deepen, &[2.0, 3.0]), (K::Widen, &[33.0, 50.0])],
        ),
        Kind::LooseYoke => (
            FOR,
            &[DRESS, ("coat", "Jacket or Coat, Seam like a Raglan Sleeve")],
            &[
                (K::Line, &[0.0, 1.0]),
                (K::BackMore, &[0.0, -1.0]),
                (K::Inset, &[0.0, 2.0]),
                (K::Short, &[1.0, 1.5]),
                (K::Apart, &[1.0, 1.5]),
                (K::Loosen, &[1.0, 1.5]),
                (K::LessBack, &[0.0, 0.5]),
                (K::Deepen, &[3.0, 6.0]),
                (K::Widen, &[40.0, 50.0]),
                (K::WidenHem, &[0.0, 3.0]),
                (K::Spread, &[1.0, 1.5]),
            ],
        ),
        Kind::LooseInside => (
            FOR,
            STAGES,
            &[
                (K::Inset, &[1.5, 1.5, 2.0, 3.5]),
                (K::Short, &[1.5, 0.5, 1.5, 2.5]),
                (K::Apart, &[1.5, 1.0, 1.5, 2.5]),
                (K::Loosen, &[2.0, 1.0, 1.5, 2.5]),
                (K::LessBack, &[0.0, 0.5, 0.5, 1.0]),
                (K::Deepen, &[6.0, 4.0, 6.0, 8.0]),
                (K::Widen, &[40.0, 50.0, 50.0, 50.0]),
                (K::WidenHem, &[0.0, 2.0, 3.0, 4.0]),
                (K::Spread, &[2.0, 1.0, 1.5, 2.5]),
            ],
        ),
        Kind::LooseOutside => (
            FOR,
            &[
                DRESS,
                WIDE,
                ("cap", "Jacket or Coat, with a Cap that Is Set In"),
                ("shoulder", "Coat, Shoulder Longer, Armhole as It Is"),
            ],
            &[
                (K::From, &[3.5, 3.5, 1.5, 4.0]),
                (K::Inset, &[-1.25, -2.0, 0.0, 0.0]),
                (K::Lower, &[3.0, 3.0, 0.0, 0.0]),
                (K::Seam, &[1.0, 1.0, 0.0, 0.0]),
                (K::Short, &[2.0, 2.5, 1.0, 0.0]),
                (K::Apart, &[2.5, 2.5, 1.5, 1.0]),
                (K::Loosen, &[2.5, 2.5, 1.5, 0.0]),
                (K::LessBack, &[0.0, 1.0, 0.5, 0.0]),
                (K::Deepen, &[8.0, 8.0, 6.0, 0.0]),
                (K::Widen, &[40.0, 50.0, 50.0, 50.0]),
                (K::WidenHem, &[0.0, 4.0, 3.0, 0.0]),
                (K::Spread, &[2.5, 2.5, 1.5, 0.0]),
            ],
        ),
        Kind::Square => (
            FOR,
            &[DRESS, COAT],
            &[
                (K::Short, &[0.5, 1.0]),
                (K::From, &[1.0, 2.0]),
                (K::Inset, &[1.0, 2.5]),
                (K::High, &[0.0, 1.0]),
                (K::Loosen, &[1.5, 1.0]),
                (K::LessBack, &[0.0, 0.5]),
                (K::Widen, &[25.0, 50.0]),
                (K::WidenHem, &[0.0, 3.0]),
            ],
        ),
        Kind::Bat => (
            FOR,
            STAGES,
            &[
                (K::Short, &[1.0, 2.0, 2.0, 2.0]),
                (K::Apart, &[3.0, 4.0, 4.0, 4.0]),
                (K::Loosen, &[1.0, 1.0, 2.0, 3.0]),
                (K::LessBack, &[0.0, 0.0, 1.0, 1.5]),
                (K::Widen, &[25.0, 50.0, 50.0, 50.0]),
                (K::Round, &[10.0, 12.0, 14.0, 16.0]),
            ],
        ),
        Kind::BatRaglan => (
            FOR,
            &[DRESS, COAT],
            &[
                (K::Neck, &[3.0, 4.0]),
                (K::Above, &[9.0, 8.0]),
                (K::Over, &[2.5, 0.0]),
                (K::Short, &[1.0, 2.0]),
                (K::Apart, &[3.0, 5.0]),
                (K::Widen, &[25.0, 50.0]),
            ],
        ),
        Kind::DrawnBat => (
            SHAPE,
            &[("long", "Long, for a Dress or Blouse"), ("coat", "Long, for a Coat"), ("wide", "Short and Wide"), ("short", "Short")],
            &[
                (K::Length, &[70.0, 70.0, 38.0, 33.0]),
                (K::Hem, &[12.0, 14.0, 18.0, 14.0]),
                (K::Deepen, &[8.0, 8.0, 7.0, 4.0]),
                (K::Widen, &[33.0, 33.0, 43.0, 50.0]),
                (K::Start, &[16.0, 16.0, 14.0, 10.0]),
                (K::Round, &[14.0, 14.0, 6.0, 5.0]),
                (K::FrontNeck, &[0.25, 0.75, 0.25, 0.25]),
                (K::WidenHem, &[0.0, 2.0, 3.0, 0.0]),
                (K::Straight, &[0.0, 1.0, 0.0, 0.0]),
            ],
        ),
        _ => return None,
    })
}

/// The choice itself, first among the values.
pub(super) fn field(kind: Kind) -> Option<Field> {
    of(kind).map(|(label, ways, _)| Field::choice("wear", label, ways))
}

/// Where the value of `key` starts with each of the ways.
pub(super) fn starts(kind: Kind, key: Key) -> Option<&'static [f64]> {
    of(kind)?.2.iter().find(|(k, _)| *k == key).map(|(_, all)| *all)
}
