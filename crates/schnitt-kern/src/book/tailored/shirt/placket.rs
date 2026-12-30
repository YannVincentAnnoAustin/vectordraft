//! An upright pleat down the front that opens lower down and hides the buttons there.

use kurbo::{Affine, Point, Vec2};

use super::super::jacket::body::waist;
use super::half::{Half, across, image, mirrored};
use crate::book::darts::shared::Res;
use crate::book::details::draw::{FOLD, STITCH, button, hole};
use crate::book::shape::torso::Role;
use crate::book::{Ask, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{close, cut, end, long, part, start, straight};
use crate::shape::{Line, backwards};

pub fn kind() -> Kind {
    Kind {
        key: "pleatPlacket",
        label: "Pleat That Becomes a Hidden Placket",
        chapter: "Shirts",
        about: "Divides one front along an upright pleat from the shoulder that opens below the chest and hides its buttons.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front"), Ask::maybe(Pick::Edge, "Waist at the side of the front")],
        fields: vec![
            Field::cm("pleat", "Width of the Pleat", 3.0, 1.5, 6.0),
            Field::cm("toCentre", "From Half the Width Towards the Centre", 2.0, -6.0, 8.0),
            Field::number("opens", "Opens Between Chest and Waist at", Unit::Percent, 50.0, 0.0, 100.0),
            Field::count("buttons", "How Many Buttons", 3.0, 1.0, 8.0),
            Field::cm("buttonUp", "Lowest Button Above the Hem", 6.0, 2.0, 20.0),
            Field::cm("gap", "From Button to Button", 10.0, 2.0, 15.0),
            Field::cm("holeLong", "Length of a Buttonhole", 1.8, 0.8, 4.0),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let h = Half::of(w, 0, Role::Centre)?;
    let (neck, shoulder, holes, side) = (h.run(Role::Neck), h.shoulder()?, h.run(Role::Armhole), h.run(Role::Side));
    let (hem, centre) = (h.run(Role::Hem), h.run(Role::Centre));
    if !h.t.darts(Role::Hem).is_empty() {
        return Err("The hem has a dart: close it or turn it elsewhere first".into());
    }
    let (chest, waist) = (end(&holes), h.turn * waist(w, 1, &h.t)?);
    let wide = w.get("pleat");
    let fold = 0.5 * chest.x - w.get("toCentre");
    let line = fold - wide;
    let room = "The pleat does not lie between the neck and the armhole: choose other measures";
    let on = |l: &Line, x: f64| across(l, x);
    let (top_line, top_fold) = (on(&shoulder, line).ok_or(room)?, on(&shoulder, fold).ok_or(room)?);
    let (low_line, low_fold) = (on(&hem, line).ok_or(room)?, on(&hem, fold).ok_or(room)?);
    let top = part(&shoulder, top_line, top_fold).ok_or(room)?;
    let low = part(&hem, low_fold, low_line).ok_or(room)?;
    // Folded back and forth, every layer ends as the front does there.
    let layer = |k: usize| (0..k).fold(low.clone(), |l, i| image(&l, fold + i as f64 * wide));
    let from = chest.y + 0.01 * w.get("opens") * (waist.y - chest.y);
    let edge = [1.0, 3.0].map(|k| fold + k * wide);
    let layers: Vec<Line> = (1..=3).rev().map(layer).collect();
    let foot = layers.first().map(start).ok_or(NO_ROOM)?;
    let up = cut(&shoulder, top_fold).ok_or(room)?[0].clone();
    let beyond = cut(&shoulder, top_line).ok_or(room)?[1].clone();
    let below = cut(&hem, low_line).ok_or(room)?[0].clone();
    let extension = Line::polyline([end(&image(&top, fold)), Point::new(edge[0], from), Point::new(edge[1], from), foot]);
    let last_hem = cut(&hem, low_fold).ok_or(room)?[1].clone();
    let laid = [long(&up) + long(&beyond) - long(&top), long(&below) + long(&last_hem) - long(&low)];
    let mut around = vec![neck.clone(), up, image(&top, fold), extension];
    around.extend(layers);
    around.push(last_hem);
    around.push(centre.clone());
    let middle = close(&around.iter().collect::<Vec<_>>());
    let (first, last) = (image(&top, line), image(&low, line));
    let sideways = close(&[&beyond, &holes, &side, &below, &last, &straight(end(&last), start(&first)), &first]);
    // What of the old front lies in each part as it was.
    let upright = |x: f64, a: &Line, b: &Line| straight(Point::new(x, start(a).y), Point::new(x, end(b).y));
    let cloth_middle =
        close(&[&neck, &cut(&shoulder, top_fold).ok_or(room)?[0], &straight(end(&top), start(&low)), &cut(&hem, low_fold).ok_or(room)?[1], &centre]);
    let cloth_side = close(&[&beyond, &holes, &side, &below, &backwards(&upright(line, &top, &low))]);
    let m = |i: usize| mirrored(fold + i as f64 * wide);
    let ways = [Affine::IDENTITY, m(0), m(0) * m(1), m(0) * m(1) * m(2)];
    let mut a = h.part("Vorderteil Mitte", &middle, Some(&cloth_middle), &ways);
    let mut b = h.part("Vorderteil Seite", &sideways, Some(&cloth_side), &[Affine::IDENTITY, mirrored(line)]);
    let down = |x: f64, from: f64, to: f64| straight(Point::new(x, from), Point::new(x, to));
    a.lines.push(h.drawn(&down(fold, end(&top).y, start(&low).y), FOLD, Look::Fold));
    for k in [1.0, 2.0] {
        let y = if k > 1.5 { start(&low).y } else { end(&low).y };
        a.lines.push(h.drawn(&down(fold + k * wide, from, y), FOLD, Look::Fold));
    }
    a.lines.push(h.drawn(&down(line, start(&top).y, end(&low).y), STITCH, Look::Help));
    b.lines.push(h.drawn(&down(line, start(&top).y, end(&low).y), FOLD, Look::Fold));
    let lowest = start(&low).y.min(end(&low).y) - w.get("buttonUp");
    let back = h.to().inverse();
    let way = back * Point::new(0.0, -1.0) - back * Point::ZERO;
    let count = w.count("buttons");
    for i in 0..count {
        let y = lowest - i as f64 * w.get("gap");
        if y < from + 1.0 {
            return Err("The buttons need more room below the place where the pleat opens: take fewer or set them closer".into());
        }
        b.lines.extend(button(back * Point::new(fold - 0.5 * wide, y), way));
        a.lines.push(hole(back * Point::new(fold + 1.5 * wide, y), way, w.get("holeLong")));
    }
    (a.count, b.count) = (1, 1);
    let mut out = Outcome::default();
    out.say("Shoulder before", long(&shoulder), Unit::Cm);
    out.say("Shoulder with the pleat laid", laid[0], Unit::Cm);
    out.say("Hem before", long(&hem), Unit::Cm);
    out.say("Hem with the pleat laid", laid[1], Unit::Cm);
    out.say("Opening from the hem up", start(&low).y - from, Unit::Cm);
    out.notes.push("This is one front only: cut the other one from the piece you clicked, which stays");
    out.notes.push("Stitch the pleat down as far as it is closed; below that the holes lie hidden under it");
    out.parts.push(a);
    let far = Vec2::new(edge[1] + wide + 6.0, 0.0);
    out.parts.push(h.aside(b, far));
    Ok(out)
}
