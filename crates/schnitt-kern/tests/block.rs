//! Reading independent blocks from pattern files, on an invented one.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, Point};
use schnitt_kern::areas::Areas;
use schnitt_kern::block::{Block, BlockError, Tidied, read};
use schnitt_kern::measure::length;

fn file(unit: &str, calculation: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<pattern><!--A comment--><version>0.7.6</version><unit>{unit}</unit><description/>
<draftBlock name="Probe"><calculation>{calculation}</calculation><modeling/><pieces/></draftBlock></pattern>"#
    )
}

/// A square of 10 units with a quarter circle and a curve.
const SQUARE: &str = r#"
<point id="1" name="A" type="single" x="1" y="2" mx="0.1" my="0.2"/>
<point id="2" name="B" type="single" x="11" y="2" mx="0.1" my="0.2"/>
<point id="3" name="C" type="single" x="11" y="12" mx="0.1" my="0.2" showPointName="false"/>
<point id="4" name="D" type="single" x="1" y="12" mx="0.1" my="0.2"/>
<line id="5" firstPoint="1" secondPoint="2" lineType="solidLine"/>
<line id="6" firstPoint="2" secondPoint="3" lineType="solidLine"/>
<line id="7" firstPoint="3" secondPoint="4" lineType="dashLine"/>
<line id="8" firstPoint="4" secondPoint="1" lineType="solidLine"/>
<line id="9" firstPoint="1" secondPoint="3" lineType="none"/>
<arc id="10" type="simple" center="1" radius="5" angle1="270" angle2="360" color="black"/>
<spline id="11" type="simpleInteractive" point1="4" point4="2" angle1="90" angle2="180" length1="3" length2="4" penStyle="solidLine"/>"#;

#[test]
fn ten_centimetres_stay_ten_in_every_unit() {
    for (unit, scale) in [("cm", 1.0), ("mm", 0.1), ("inch", 2.54)] {
        let blocks = read(&file(unit, SQUARE)).unwrap();
        assert_eq!(blocks.len(), 1);
        let b = &blocks[0];
        assert_eq!((b.name.as_str(), b.dependent, b.lines.len()), ("Probe", 0, 6), "the line drawn with no pen is left out");
        for side in &b.lines[..4] {
            assert!((length(&side.line) - 10.0 * scale).abs() < 1e-9);
        }
        assert_eq!(b.lines.iter().map(|l| l.dashed).collect::<Vec<_>>(), [false, false, true, false, false, false]);
        assert_eq!(b.labels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["A", "B", "D"]);
        assert!(b.labels[0].at.distance(Point::new(1.1 * scale, 2.2 * scale)) < 1e-9);
    }
}

#[test]
fn angles_turn_to_the_top() {
    let b = &read(&file("cm", SQUARE)).unwrap()[0];
    // From 270 (below the centre) to 360 degrees (right of it).
    let arc = &b.lines[4].line;
    assert!(arc.nodes[0].p.distance(Point::new(1.0, 7.0)) < 1e-9 && arc.nodes.last().unwrap().p.distance(Point::new(6.0, 2.0)) < 1e-9, "{arc:?}");
    assert!((length(arc) - 2.5 * std::f64::consts::PI).abs() < 1e-5);
    for s in arc.iter_segments() {
        assert!((s.eval(0.4).distance(Point::new(1.0, 2.0)) - 5.0).abs() < 1e-5);
    }
    let curve = &b.lines[5].line;
    assert!(curve.nodes[0].h_out.distance(Point::new(1.0, 9.0)) < 1e-9, "up from D");
    assert!(curve.nodes[1].h_in.distance(Point::new(7.0, 2.0)) < 1e-9, "to the left of B");
}

#[test]
fn curves_through_points_and_bezier_paths() {
    let b = &read(&file(
        "cm",
        r#"
<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="single" x="10" y="0"/>
<point id="3" name="C" type="single" x="20" y="5"/><point id="4" name="D" type="single" x="3" y="3"/>
<spline id="5" type="pathInteractive"><pathPoint pSpline="1" angle1="180" angle2="0" length1="0" length2="2"/>
<pathPoint pSpline="2" angle1="180" angle2="0" length1="3" length2="1"/><pathPoint pSpline="3" angle1="90" angle2="270" length1="2" length2="0"/></spline>
<spline id="6" type="cubicBezier" point1="1" point2="4" point3="2" point4="3"/>
<spline id="7" type="cubicBezierPath"><pathPoint pSpline="1"/><pathPoint pSpline="4"/><pathPoint pSpline="2"/><pathPoint pSpline="3"/><pathPoint pSpline="2"/><pathPoint pSpline="4"/><pathPoint pSpline="1"/></spline>
<elArc id="8" type="simple" center="1" radius1="5" radius2="3" angle1="0" angle2="90" rotationAngle="0"/>"#,
    ))
    .unwrap()[0];
    assert_eq!((b.dependent, b.lines.len()), (0, 4));
    let path = &b.lines[0].line;
    assert_eq!(path.nodes.len(), 3);
    assert!(path.nodes[1].h_in.distance(Point::new(7.0, 0.0)) < 1e-9 && path.nodes[1].h_out.distance(Point::new(11.0, 0.0)) < 1e-9);
    assert!(path.nodes[2].h_in.distance(Point::new(20.0, 3.0)) < 1e-9);
    let bezier = &b.lines[1].line;
    assert_eq!((bezier.nodes[0].h_out, bezier.nodes[1].h_in), (Point::new(3.0, 3.0), Point::new(10.0, 0.0)));
    // A path back to its start is closed.
    let round = &b.lines[2].line;
    assert!(round.closed && round.nodes.len() == 2, "{round:?}");
    assert_eq!((round.nodes[0].h_in, round.nodes[1].h_out), (Point::new(3.0, 3.0), Point::new(10.0, 0.0)));
    let ellipse = &b.lines[3].line;
    assert!(ellipse.nodes[0].p.distance(Point::new(5.0, 0.0)) < 1e-9 && ellipse.nodes.last().unwrap().p.distance(Point::new(0.0, -3.0)) < 1e-9);
}

#[test]
fn what_hangs_on_formulas_is_counted() {
    let b = &read(&file(
        "cm",
        r#"<point id="1" name="A" type="single" x="0" y="0"/>
<point id="2" name="B" type="endLine" basePoint="1" angle="0" length="@bust/4" lineType="solidLine"/>
<line id="3" firstPoint="1" secondPoint="2" lineType="solidLine"/>
<arc id="4" type="simple" center="1" radius="Line_A_B" angle1="0" angle2="90"/>
<operation id="5" type="rotation" center="1" angle="45" suffix="r"><source/><destination/></operation>"#,
    ))
    .unwrap()[0];
    assert_eq!((b.dependent, b.lines.len()), (4, 0));
}

#[test]
fn other_files_are_refused() {
    assert!(matches!(read("PK\u{3}\u{4}"), Err(BlockError::NotXml(_))));
    assert_eq!(read("<svg/>"), Err(BlockError::NotAPattern));
    assert_eq!(read(&file("ell", "")), Err(BlockError::Unit("ell".into())));
    assert_eq!(read("<pattern><unit>cm</unit></pattern>"), Ok(vec![]));
}

#[test]
fn small_gaps_close_and_doubles_go() {
    // The right side ends 0.4 mm before the bottom, and the left one is there twice, once dashed. A
    // line that begins 3 mm above the top does not miss it: it is meant to end there.
    let text = r#"
<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="single" x="10" y="0"/>
<point id="3" name="C" type="single" x="9" y="9.96"/><point id="4" name="D" type="single" x="0" y="10"/>
<point id="5" name="E" type="single" x="12" y="10"/><point id="6" name="F" type="single" x="0.3" y="-0.3"/><point id="7" name="G" type="single" x="0.3" y="-5"/>
<line id="10" firstPoint="1" secondPoint="2"/><line id="11" firstPoint="2" secondPoint="3"/>
<line id="12" firstPoint="4" secondPoint="5"/><line id="13" firstPoint="4" secondPoint="1" lineType="dashLine"/>
<line id="14" firstPoint="1" secondPoint="4"/><line id="15" firstPoint="6" secondPoint="7" lineType="dotLine"/>"#;
    let mut b = read(&file("cm", text)).unwrap().remove(0);
    let enclosed =
        |b: &Block| Areas::of(&b.lines.iter().map(|d| d.line.clone()).collect::<Vec<_>>()).is_ok_and(|a| a.at(Point::new(3.0, 5.0)).is_some());
    assert!(!enclosed(&b));
    let done = b.tidy();
    assert_eq!((done.doubles, done.moved), (1, 1), "{done:?}");
    assert!((done.farthest - 0.04).abs() < 1e-9);
    assert_eq!(b.lines.len(), 5);
    assert!(b.lines.iter().filter(|d| d.dashed).count() == 1, "the solid line of the two is kept");
    let end = b.lines[1].line.nodes[1].p;
    assert!(end.distance(Point::new(9.0, 10.0)) < 1e-9, "{end:?}");
    assert!(enclosed(&b));
    // Nothing is left to do.
    assert_eq!(b.tidy(), Tidied::default());
}

#[test]
fn an_end_that_moves_takes_the_line_that_ends_on_it_along() {
    // The dividing line ends on the middle of the top line, whose own end moves by almost 1 mm.
    let points = [(1, 10.0, 0.0), (2, 10.0, 30.0), (3, 0.0, 0.0), (4, 20.0, 0.0), (5, 20.05, -0.07), (6, 20.0, 30.0), (7, 0.0, 30.0)];
    let lines = [(1, 2), (3, 4), (5, 6), (6, 7), (7, 3)];
    let mut text: String = points.iter().map(|(i, x, y)| format!(r#"<point id="{i}" name="P{i}" type="single" x="{x}" y="{y}"/>"#)).collect();
    text.extend(lines.iter().enumerate().map(|(k, (a, b))| format!(r#"<line id="{}" firstPoint="{a}" secondPoint="{b}"/>"#, 20 + k)));
    let mut b = read(&file("cm", &text)).unwrap().remove(0);
    b.tidy();
    let lines: Vec<schnitt_kern::Line> = b.lines.iter().map(|d| d.line.clone()).collect();
    let areas = Areas::of(&lines).unwrap();
    let (left, right) = (areas.at((5.0, 15.0).into()), areas.at((15.0, 15.0).into()));
    assert!(left.is_some() && right.is_some() && left != right);
}

#[test]
fn the_unit_is_never_guessed() {
    let line = r#"<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="single" x="100" y="0"/><line id="3" firstPoint="1" secondPoint="2"/>"#;
    let b = read(&file("<!-- unit -->mm", line)).unwrap();
    assert!((b[0].bounds().unwrap().width() - 10.0).abs() < 1e-9);
    assert!(matches!(read(&file("", line)), Err(BlockError::Unit(_))));
    assert!(matches!(read(&file("cm", line).replace("<unit>cm</unit>", "")), Err(BlockError::Unit(_))));
}

/// A bag of 20 × 30: its top edge is an arc that starts left of the bag, and the edge right of the
/// curve's end is straight. A notch divides the curve down the right side.
const PIECES: &str = r#"<?xml version="1.0" encoding="UTF-8"?><pattern><unit>cm</unit><draftBlock name="Beutel"><calculation>
<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="M" type="single" x="5" y="0"/>
<point id="3" name="B" type="single" x="15" y="0"/><point id="4" name="C" type="single" x="20" y="0"/>
<point id="5" name="D" type="single" x="20" y="30"/><point id="6" name="E" type="single" x="5" y="30"/>
<point id="7" name="N" type="single" x="20" y="12"/><point id="8" name="S" type="single" x="10" y="8"/>
<point id="9" name="X" type="endLine" basePoint="1" angle="0" length="@hueft/4"/>
<spline id="20" type="simpleInteractive" point1="3" point4="1" angle1="180" angle2="0" length1="4" length2="4"/>
<spline id="21" type="simpleInteractive" point1="4" point4="5" angle1="270" angle2="90" length1="10" length2="10"/>
</calculation><modeling>
<point id="102" idObject="2" type="modeling"/><point id="103" idObject="3" type="modeling"/><point id="104" idObject="4" type="modeling"/>
<point id="105" idObject="5" type="modeling"/><point id="106" idObject="6" type="modeling"/><point id="107" idObject="7" type="modeling"/>
<point id="108" idObject="8" type="modeling"/><point id="109" idObject="9" type="modeling"/>
<spline id="120" idObject="20" type="modelingSpline"/><spline id="121" idObject="21" type="modelingSpline"/>
<path id="130" name="Falte" type="2" lineType="dashLine"><nodes><node idObject="103" type="NodePoint"/><node idObject="108" type="NodePoint"/></nodes></path>
</modeling><pieces>
<piece id="200" name="Beutel"><nodes>
<node idObject="102" type="NodePoint"/><node idObject="120" reverse="1" type="NodeSpline"/><node idObject="104" type="NodePoint"/>
<node idObject="121" reverse="0" type="NodeSpline"/><node idObject="107" notch="true" type="NodePoint"/><node idObject="121" reverse="0" type="NodeSpline"/>
<node idObject="105" type="NodePoint"/><node idObject="108" excluded="true" type="NodePoint"/><node idObject="106" type="NodePoint"/>
</nodes><iPaths><record path="130"/></iPaths></piece>
<piece id="201" name="Unbekannt"><nodes><node idObject="102" type="NodePoint"/><node idObject="109" type="NodePoint"/><node idObject="105" type="NodePoint"/></nodes></piece>
</pieces></draftBlock></pattern>"#;

#[test]
fn a_piece_takes_from_its_curves_what_lies_between_its_points() {
    let b = &read(PIECES).unwrap()[0];
    assert_eq!((b.pieces.len(), b.untold), (1, 1), "the piece that hangs on a formula is told, not guessed");
    let piece = &b.pieces[0];
    // M, the end of the top curve, C, D and E: the notch is no corner, and nothing sticks out left.
    assert_eq!(piece.outline.nodes.len(), 5, "{:?}", piece.outline);
    assert!(piece.outline.closed && (schnitt_kern::measure::area(&piece.outline) - 450.0).abs() < 1e-6);
    let seams: Vec<f64> = schnitt_kern::measure::seams(&piece.outline).iter().map(|s| s.length).collect();
    assert!((seams.iter().sum::<f64>() - 90.0).abs() < 1e-6, "{seams:?}");
    assert_eq!(piece.notches, [Point::new(20.0, 12.0)]);
    assert_eq!((piece.inner.len(), piece.inner[0].dashed), (1, true));
    assert!((length(&piece.inner[0].line) - 5.0_f64.hypot(8.0)).abs() < 1e-9);

    // The pieces turn with their block.
    let turned = b.clone().turned(kurbo::Affine::translate((3.0, 4.0)));
    assert_eq!(turned.pieces[0].notches, [Point::new(23.0, 16.0)]);
    assert!(turned.pieces[0].outline.nodes[0].p.distance(piece.outline.nodes[0].p + (3.0, 4.0)) < 1e-9);
}

/// Two pieces that lie on each other, `apart` cm from side to side: a small one, and a larger one that is
/// worked out from it.
fn two_pieces(apart: f64) -> String {
    let point = |id: u32, x: f64, y: f64| format!(r#"<point id="{id}" name="P{id}" type="single" x="{x}" y="{y}"/>"#);
    let on = |id: u32, base: u32, angle: f64, length: f64| {
        format!(r#"<point id="{id}" name="P{id}" type="endLine" basePoint="{base}" angle="{angle}" length="{length}" lineType="none"/>"#)
    };
    let line = |id: u32, a: u32, b: u32, pen: &str| format!(r#"<line id="{id}" firstPoint="{a}" secondPoint="{b}" lineType="{pen}"/>"#);
    let calculation = [
        // The small one: 1 to 4, with a point 5 of its own above it.
        point(1, 0.0, 0.0),
        on(2, 1, 0.0, 20.0),
        on(3, 2, 270.0, 40.0),
        on(4, 1, 270.0, 40.0),
        on(5, 1, 0.0, 10.0),
        // The large one begins at the small one's corner.
        on(6, 1, 0.0, apart),
        on(7, 6, 0.0, 24.0),
        on(8, 7, 270.0, 44.0),
        on(9, 6, 270.0, 44.0),
        on(10, 6, 0.0, 12.0),
        line(20, 5, 4, "dashLine"),
        line(21, 10, 9, "dashLine"),
        line(22, 1, 3, "dashLine"),
        line(23, 6, 7, "solidLine"),
    ]
    .concat();
    let used: String = (1..=9).map(|i| format!(r#"<point id="{}" idObject="{i}" type="modeling"/>"#, 100 + i)).collect();
    let piece = |name: &str, ids: std::ops::RangeInclusive<u32>| {
        let nodes: String = ids.map(|i| format!(r#"<node idObject="{}" type="NodePoint"/>"#, 100 + i)).collect();
        format!(r#"<piece name="{name}"><nodes>{nodes}</nodes></piece>"#)
    };
    let pieces = format!("<modeling>{used}</modeling><pieces>{}{}</pieces>", piece("Vorn", 1..=4), piece("Hinten", 6..=9));
    file("cm", &calculation).replace("<modeling/><pieces/>", &pieces)
}

#[test]
fn a_piece_that_lies_on_another_keeps_its_own_construction_lines() {
    let of = |apart: f64| {
        let recipe = schnitt_kern::recipe::Recipe::read(&two_pieces(apart)).unwrap();
        let solved = recipe.solve(&schnitt_kern::recipe::Measures::default()).unwrap();
        assert_eq!(solved.unsolved, []);
        solved.blocks[0].lines.iter().map(|d| d.of.clone()).collect::<Vec<_>>()
    };
    // The diagonal of the small one lies between points that the large one hangs on, too, but on the
    // edge of the small one only.
    assert_eq!(of(2.0), [vec![0], vec![1], vec![0], vec![1]]);
    // Side by side, the lines of one may run on over the other.
    assert!(of(30.0).iter().all(|of| of == &[0, 1]));
}
