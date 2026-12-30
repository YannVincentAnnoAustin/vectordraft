//! Pattern files that are worked out with measures, on invented ones. What a tool should give is
//! worked out here again, from the geometry alone.

#![allow(clippy::unwrap_used)]

use kurbo::{ParamCurve, ParamCurveArclen, Point};
use proptest::prelude::*;
use schnitt_kern::block;
use schnitt_kern::measure::{area, length};
use schnitt_kern::recipe::{Fault, Formula, FormulaError, Measures, Recipe, RecipeError, Solved};

fn value(text: &str) -> Result<f64, FormulaError> {
    let known = |name: &str| match name {
        "@Bu" => Ok(90.0),
        "@Älg_2" => Ok(60.0),
        "#Null" => Ok(0.0),
        "Line_A1_B" => Ok(12.5),
        _ => Err(FormulaError::Unknown(name.to_owned())),
    };
    Formula::read(text)?.value(known)
}

#[test]
fn formulas_follow_the_rules_of_arithmetic() {
    let deg = std::f64::consts::PI / 180.0;
    for (text, want) in [
        ("1+2*3-4/8", 6.5),
        ("(1+2)*3", 9.0),
        ("10-4-3", 3.0),
        ("24/4/2", 3.0),
        ("2^3^2", 512.0),
        ("-2^2", -4.0),
        ("2^-1*6", 3.0),
        ("2*-3+--1", -5.0),
        ("1,5+.5", 2.0),
        ("2.5e1", 25.0),
        ("@Bu/2 + @Älg_2", 105.0),
        ("@Bu/2 + @A\u{308}lg_2", 105.0),
        ("Line_A1_B*2", 25.0),
        ("3>2", 1.0),
        ("3<=2", 0.0),
        ("(@Bu>=90)+(@Bu==90)+(@Bu!=90)", 2.0),
        ("1+1>1", 1.0),
        ("0||2&&0", 0.0),
        ("5&&-3", 1.0),
        ("!0+!7", 1.0),
        ("@Bu>100?1:@Bu>80?2:3", 2.0),
        ("(1?2:3)*4", 8.0),
        // The way that is not taken does not count.
        ("#Null>0?1/#Null:7", 7.0),
        ("#Null==0||1/#Null>2", 1.0),
        ("max(1;7;3)-min(4;2;9)", 5.0),
        ("sum(1;2;3)+avg(4;8)", 12.0),
        ("max((1+2);min(5;4))", 4.0),
        ("sqrt(16)+abs(-3)+sign(-9)", 6.0),
        ("floor(-1.5)+ceil(1.2)+rint(2.6)+round(1.4)", 4.0),
        ("fmod(7.5;2)", 1.5),
        ("sinD(30)+cosD(60)+tanD(45)", 2.0),
        ("asinD(0.5)+acosD(0.5)+atanD(1)", 135.0),
        ("sin(_pi/6)*2+cos(0)", 2.0),
        ("tan(0.3)", 0.3_f64.tan()),
        ("asin(0.3)+acos(0.3)", 90.0 * deg),
        ("atan(1)+atan2(1;-1)", 180.0 * deg),
        ("degTorad(180)-_pi+radTodeg(_pi)", 180.0),
        ("ln(exp(2))+log10(1000)+log2(8)+log(100)", 10.0),
        ("sinh(1)-(exp(1)-exp(-1))/2+cosh(0)+tanh(0)", 1.0),
        ("asinh(sinh(0.7))+acosh(cosh(0.7))+atanh(tanh(0.7))", 2.1),
    ] {
        let got = value(text);
        assert!(got.as_ref().is_ok_and(|v| (v - want).abs() < 1e-9), "{text}: {got:?} is not {want}");
    }
}

#[test]
fn a_wrong_formula_tells_what_is_wrong() {
    for text in ["", "  "] {
        assert_eq!(value(text), Err(FormulaError::Empty));
    }
    for (text, found) in [("1+*2", "*"), ("2 3", "3"), ("(1;2)", ";"), ("1)", ")"), ("max(1,2,3)", ",3"), ("@Bu = 3", "="), ("3x", "x"), ("$", "$")] {
        let got = value(text);
        // Whatever it is told as, it is told and no value is made up.
        assert!(got.is_err(), "{text}: {got:?} at {found}");
    }
    assert_eq!(value("1+*2"), Err(FormulaError::Unexpected { found: "*".into(), at: 3 }));
    assert_eq!(value("(1+2"), Err(FormulaError::Ends));
    assert!(value("@Fehlt*2").unwrap_err().to_string().contains("@Fehlt"));
    assert_eq!(value("wurzel(4)"), Err(FormulaError::Function("wurzel".into())));
    assert_eq!(value("sqrt(4;5)"), Err(FormulaError::Arguments { name: "sqrt".into(), given: 2 }));
    assert_eq!(value("max()"), Err(FormulaError::Arguments { name: "max".into(), given: 0 }));
    for text in ["1/0", "sqrt(-1)", "asinD(2)", "0*(1/0)", "(sqrt(-1)>2)+1", "ln(0)", "10^400", "sqrt(-1)?1:2"] {
        assert!(matches!(value(text), Err(FormulaError::NoNumber(_))), "{text}");
    }
}

// ---- Drawings ----

fn file(unit: &str, variables: &[(&str, &str)], calculation: &str, rest: &str) -> String {
    let variables: String = variables.iter().map(|(n, f)| format!(r#"<variable name="{n}" formula="{}"/>"#, f.replace('<', "&lt;"))).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><pattern><unit>{unit}</unit><description>Eine Probe</description><notes>Notiz</notes>
<measurements>Masse/probe.smis</measurements><variables>{variables}</variables>
<draftBlock name="Probe"><calculation>{calculation}</calculation>{rest}</draftBlock></pattern>"#
    )
}

/// Three points that hang on nothing: A at 0, 0, B 10 to its right and C 6 below 8 to the right.
const POINTS: &str = r#"<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="single" x="10" y="0"/>
<point id="3" name="C" type="single" x="8" y="6"/>"#;

fn solved(calculation: &str) -> Solved {
    let text = file("cm", &[], &format!("{POINTS}{calculation}"), "");
    Recipe::read(&text).unwrap().solve(&Measures::default()).unwrap()
}

fn place(s: &Solved, name: &str) -> Point {
    s.blocks.iter().flat_map(|b| &b.labels).find(|l| l.name == name).unwrap().point
}

/// The point `P` that a tool with these attributes gives.
fn tool(attributes: &str) -> Point {
    let s = solved(&format!(r#"<point id="50" name="P" {attributes}/>"#));
    assert!(s.unsolved.is_empty() && s.blocks[0].dependent == 0, "{attributes}: {:?}", s.unsolved);
    place(&s, "P")
}

fn fault(attributes: &str) -> Fault {
    let s = solved(&format!(r#"<point id="50" name="P" {attributes}/>"#));
    assert_eq!((s.unsolved.len(), s.blocks[0].dependent), (1, 1), "{attributes}");
    s.unsolved[0].fault.clone()
}

#[track_caller]
fn near(p: Point, q: impl Into<Point>) {
    let q = q.into();
    assert!(p.distance(q) < 1e-6, "{p:?} is not {q:?}");
}

const A: Point = Point::new(0.0, 0.0);
const B: Point = Point::new(10.0, 0.0);
const C: Point = Point::new(8.0, 6.0);

#[test]
fn points_at_a_distance() {
    near(tool(r#"type="endLine" basePoint="3" angle="90" length="2+1""#), (8.0, 3.0));
    near(tool(r#"type="endLine" basePoint="1" angle="210" length="4""#), (-(12.0_f64.sqrt()), 2.0));
    near(tool(r#"type="alongLine" firstPoint="1" secondPoint="3" length="5""#), (4.0, 3.0));
    near(tool(r#"type="alongLine" firstPoint="1" secondPoint="3" length="CurrentLength+2.5""#), (10.0, 7.5));
    near(tool(r#"type="alongLine" firstPoint="1" secondPoint="3" length="-5""#), (-4.0, -3.0));
    // Square to the way from A to B: up, as seen when walking to the right with the left hand.
    near(tool(r#"type="normal" firstPoint="1" secondPoint="2" length="3" angle="0""#), (0.0, -3.0));
    near(tool(r#"type="normal" firstPoint="1" secondPoint="2" length="3" angle="180""#), (0.0, 3.0));
    near(tool(r#"type="normal" firstPoint="2" secondPoint="1" length="3" angle="90""#), (13.0, 0.0));
}

#[test]
fn the_bisector_halves_the_angle() {
    let p = tool(r#"type="bisector" firstPoint="2" secondPoint="1" thirdPoint="3" length="7""#);
    assert!((p.distance(A) - 7.0).abs() < 1e-9);
    let angle = |q: Point| q.y.atan2(q.x);
    assert!((angle(p) - angle(C) / 2.0).abs() < 1e-9, "half way between B and C");
}

#[test]
fn points_where_lines_meet() {
    let p = tool(r#"type="height" basePoint="3" p1Line="1" p2Line="2""#);
    near(p, (8.0, 0.0));
    near(tool(r#"type="intersectXY" firstPoint="3" secondPoint="2""#), (8.0, 0.0));
    // From A through C, and from B straight down: at x = 10.
    near(tool(r#"type="lineIntersectAxis" basePoint="2" angle="270" p1Line="1" p2Line="3""#), (10.0, 7.5));
    // The axis runs both ways.
    near(tool(r#"type="lineIntersectAxis" basePoint="2" angle="90" p1Line="1" p2Line="3""#), (10.0, 7.5));
    let s = solved(
        r#"<point id="4" name="D" type="endLine" basePoint="2" angle="270" length="1"/>
<point id="5" name="P" type="lineIntersect" p1Line1="1" p2Line1="3" p1Line2="2" p2Line2="4"/>"#,
    );
    near(place(&s, "P"), (10.0, 7.5));
    assert_eq!(fault(r#"type="lineIntersectAxis" basePoint="3" angle="0" p1Line="1" p2Line="2""#), Fault::NoMeeting);
    assert_eq!(fault(r#"type="height" basePoint="3" p1Line="1" p2Line="1""#), Fault::NoDirection);
}

#[test]
fn points_on_circles() {
    // The first place is right of the way from the first centre to the second, as seen on the way.
    let circles =
        |cross: u8| tool(&format!(r#"type="pointOfIntersectionCircles" c1Center="1" c1Radius="8" c2Center="2" c2Radius="6" crossPoint="{cross}""#));
    let (right, left) = (circles(1), circles(2));
    for p in [right, left] {
        assert!((p.distance(A) - 8.0).abs() < 1e-9 && (p.distance(B) - 6.0).abs() < 1e-9);
    }
    assert!(right.y > 0.0 && left.y < 0.0, "going right, the right hand is below");
    let apart = r#"type="pointOfIntersectionCircles" c1Center="1" c1Radius="3" c2Center="2" c2Radius="6" crossPoint="1""#;
    assert_eq!(fault(apart), Fault::NoMeeting);

    let shoulder = |length: f64| tool(&format!(r#"type="shoulder" p1Line="1" p2Line="2" pShoulder="3" length="{length}""#));
    let p = shoulder(10.0);
    assert!(p.x > 10.0 && p.y.abs() < 1e-9 && (p.distance(C) - 10.0).abs() < 1e-9);
    near(shoulder(3.0), B);

    let p = tool(r#"type="pointOfContact" center="3" radius="8" firstPoint="1" secondPoint="2""#);
    assert!(p.y.abs() < 1e-9 && (0.0..10.0).contains(&p.x) && (p.distance(C) - 8.0).abs() < 1e-9);
    assert_eq!(fault(r#"type="pointOfContact" center="3" radius="6.1" firstPoint="1" secondPoint="2""#), Fault::Several);

    // B lies on the axis itself, so the other place is meant: under C.
    near(tool(r#"type="triangle" axisP1="1" axisP2="2" firstPoint="2" secondPoint="3""#), (8.0, 0.0));
}

/// The place that is `want` along a curve, found by walking it in small steps.
fn walked(line: &schnitt_kern::Line, want: f64) -> Point {
    let mut gone = 0.0;
    let mut last = line.nodes[0].p;
    for s in line.iter_segments() {
        for k in 1..=20_000 {
            let p = s.eval(f64::from(k) / 20_000.0);
            gone += p.distance(last);
            last = p;
            if gone >= want {
                return p;
            }
        }
    }
    last
}

const CURVES: &str = r#"<spline id="10" type="simpleInteractive" point1="1" point4="2" angle1="60" angle2="100" length1="4" length2="Line_A_B/2"/>
<spline id="11" type="pathInteractive"><pathPoint pSpline="1" angle1="135" angle2="315" length1="0" length2="2"/>
<pathPoint pSpline="3" angle1="AngleLine_A_C+180" angle2="AngleLine_A_C" length1="3" length2="1"/>
<pathPoint pSpline="2" angle1="270" angle2="90" length1="2" length2="0"/></spline>"#;

#[test]
fn points_cut_curves_at_a_length() {
    let of = |rest: &str| solved(&format!("{CURVES}{rest}"));
    let s = of(r#"<point id="50" name="P" type="cutSpline" spline="10" length="4"/>
<point id="51" name="Q" type="cutSplinePath" splinePath="11" length="12"/>
<point id="52" name="R" type="cutSplinePath" splinePath="11" length="3" direction="backward"/>
<point id="53" name="S" type="cutSplinePath" splinePath="11" length="CurrentLength/2" direction="forward"/>
<point id="60" name="PP" type="endLine" basePoint="1" angle="0" length="Spl_A_P"/>
<point id="61" name="PE" type="endLine" basePoint="1" angle="0" length="Spl_P_B"/>
<point id="62" name="PW" type="endLine" basePoint="1" angle="0" length="Spl_A_B"/>
<point id="63" name="QE" type="endLine" basePoint="1" angle="0" length="SplPath_Q_B+SplPath_A_Q"/>
<point id="64" name="QW" type="endLine" basePoint="1" angle="0" length="SplPath_A_B"/>
<point id="65" name="W" type="endLine" basePoint="1" angle="Angle1Spl_A_B" length="C2LengthSpl_A_B"/>"#);
    assert!(s.unsolved.is_empty(), "{:?}", s.unsolved);
    let (one, path) = (&s.blocks[0].lines[0].line, &s.blocks[0].lines[1].line);
    assert!(place(&s, "P").distance(walked(one, 4.0)) < 1e-3);
    assert!(place(&s, "Q").distance(walked(path, 12.0)) < 2e-3);
    assert!(place(&s, "R").distance(walked(path, length(path) - 3.0)) < 2e-3);
    assert!(place(&s, "S").distance(walked(path, length(path) / 2.0)) < 2e-3);
    let far = |name: &str| place(&s, name).x;
    assert!((far("PP") - 4.0).abs() < 1e-5 && (far("PP") + far("PE") - far("PW")).abs() < 1e-5);
    assert!((far("PW") - length(one)).abs() < 1e-5 && (far("QW") - length(path)).abs() < 1e-5 && (far("QE") - far("QW")).abs() < 1e-5);
    near(place(&s, "W"), (2.5, -5.0 * 0.75_f64.sqrt()));
    for long in ["0", "-1", "40"] {
        assert_eq!(of(&format!(r#"<point id="50" name="P" type="cutSpline" spline="10" length="{long}"/>"#)).unsolved[0].fault, Fault::OffCurve);
    }
}

#[test]
fn points_where_an_axis_meets_a_curve() {
    let of = |attributes: &str| solved(&format!(r#"{CURVES}<point id="50" name="P" type="curveIntersectAxis" {attributes}/>"#));
    // Straight up from the middle of A and B.
    let middle = r#"<point id="4" name="M" type="alongLine" firstPoint="1" secondPoint="2" length="CurrentLength/2"/>"#;
    let s = solved(&format!(
        r#"{CURVES}{middle}<point id="50" name="P" type="curveIntersectAxis" basePoint="4" angle="90" curve="10"/>
<point id="51" name="Q" type="curveIntersectAxis" basePoint="4" angle="270" curve="10"/>
<point id="52" name="L" type="endLine" basePoint="1" angle="0" length="Spl_A_P"/>"#
    ));
    let line = &s.blocks[0].lines[0].line;
    let p = place(&s, "P");
    assert!((p.x - 5.0).abs() < 1e-7 && p.y < 0.0 && line.nearest(p).unwrap().distance < 1e-6);
    assert!((place(&s, "L").x - line.segment(0).unwrap().subsegment(0.0..line.nearest(p).unwrap().t).arclen(1e-7)).abs() < 1e-4);
    // Nothing lies ahead, so the place behind counts.
    near(place(&s, "Q"), p);
    let far = of(r#"basePoint="3" angle="0" curve="10""#);
    assert_eq!(far.unsolved[0].fault, Fault::NoMeeting);
    // The nearest of several places ahead: from the left the curve is met on its way up.
    let s = solved(&format!(
        r#"{CURVES}<point id="4" name="M" type="endLine" basePoint="1" angle="180" length="5"/><point id="5" name="N" type="endLine" basePoint="4" angle="90" length="2"/>
<point id="50" name="P" type="curveIntersectAxis" basePoint="5" angle="0" curve="10"/>"#
    ));
    let p = place(&s, "P");
    assert!((p.y + 2.0).abs() < 1e-7 && p.x < 5.0, "{p:?}");
    // A nearer place behind the point: programs differ in which one they take.
    let s = solved(&format!(
        r#"{CURVES}<point id="5" name="N" type="single" x="4" y="-2"/><point id="50" name="P" type="curveIntersectAxis" basePoint="5" angle="0" curve="10"/>"#
    ));
    assert_eq!(s.unsolved[0].fault, Fault::Several);
}

#[test]
fn arcs_run_from_angle_to_angle_or_for_a_length() {
    let s = solved(
        r#"<arc id="10" type="simple" center="1" radius="Line_A_B/2" angle1="0" angle2="AngleLine_B_A/2"/>
<arc id="11" type="arcWithLength" center="1" radius="5" angle1="0" length="3"/>
<elArc id="12" type="simple" center="1" radius1="4" radius2="2" angle1="0" angle2="180" rotationAngle="90"/>
<point id="50" name="P" type="cutArc" arc="10" length="3"/>
<point id="51" name="Q" type="arcIntersectAxis" arc="10" basePoint="1" angle="30"/>"#,
    );
    assert!(s.unsolved.is_empty(), "{:?}", s.unsolved);
    let ends = |i: usize| s.blocks[0].lines[i].line.nodes.last().unwrap().p;
    near(ends(0), (0.0, -5.0));
    let along = Point::new(5.0 * 0.6_f64.cos(), -5.0 * 0.6_f64.sin());
    assert!(ends(1).distance(along) < 1e-5 && place(&s, "P").distance(along) < 1e-5);
    near(ends(2), (0.0, 4.0));
    assert!(place(&s, "Q").distance(Point::new(5.0 * 0.75_f64.sqrt(), -2.5)) < 1e-5);
}

/// What an operation is made of, and where it should put a point.
type Check = (&'static str, fn(Point) -> Point);

#[test]
fn copies_are_mirrored_turned_and_moved() {
    let copy = |attributes: &str| {
        solved(&format!(
            r#"{CURVES}<operation id="20" suffix="x" {attributes}><source><item idObject="3"/><item idObject="10" lineType="dashLine"/></source>
<destination><item idObject="21" mx="1" my="0"/><item idObject="22"/></destination></operation>
<point id="50" name="P" type="alongLine" firstPoint="1" secondPoint="21" length="Line_A_Cx/2"/>"#
        ))
    };
    let checks: [Check; 3] = [
        (r#"type="flippingByLine" p1Line="1" p2Line="2""#, |p| Point::new(p.x, -p.y)),
        // A quarter to the left around B.
        (r#"type="rotation" center="2" angle="45*2""#, |p| Point::new(10.0 + p.y, 10.0 - p.x)),
        (r#"type="moving" angle="90" length="3" rotationAngle="0" center="0""#, |p| Point::new(p.x, p.y - 3.0)),
    ];
    for (attributes, by) in checks {
        let s = copy(attributes);
        assert!(s.unsolved.is_empty() && s.blocks[0].dependent == 0, "{:?}", s.unsolved);
        near(place(&s, "Cx"), by(C));
        near(place(&s, "P"), A.midpoint(by(C)));
        let (from, to) = (&s.blocks[0].lines[0], &s.blocks[0].lines[2]);
        assert!(to.dashed && !from.dashed);
        for (a, b) in from.line.iter_segments().zip(to.line.iter_segments()) {
            for t in [0.0, 0.3, 1.0] {
                near(b.eval(t), by(a.eval(t)));
            }
        }
    }
    let s = copy(r#"type="moving" angle="90" length="3" rotationAngle="20" center="0""#);
    assert!(matches!(s.unsolved[0].fault, Fault::Kind(_)));
    assert_eq!(s.unsolved[1].fault, Fault::HangsOn("operation 20".into()), "what hangs on its copies tells it");
}

#[test]
fn what_is_not_known_is_told_and_not_guessed() {
    let s = solved(
        r#"<point id="4" name="D" type="trueDarts"/><point id="5" name="E" type="endLine" basePoint="4" angle="0" length="1"/>
<point id="6" name="F" type="endLine" basePoint="1" angle="0" length="Line_A_D"/><line id="7" firstPoint="1" secondPoint="5"/><line id="8" firstPoint="1" secondPoint="2"/>
<point id="9" name="G" type="endLine" basePoint="1" angle="0" length="Line_A_Fehlt"/><operation id="12" type="flippingByAxis" axisType="1" center="1"/>"#,
    );
    let told: Vec<(&str, &Fault)> = s.unsolved.iter().map(|u| (u.object.as_str(), &u.fault)).collect();
    assert_eq!(told.iter().map(|t| t.0).collect::<Vec<_>>(), ["D", "E", "F", "line 7", "G", "operation 12"]);
    assert_eq!(told[1].1, &Fault::HangsOn("D".into()));
    assert!(told[2].1.to_string().contains('D') && told[4].1.to_string().contains("Line_A_Fehlt"), "{told:?}");
    assert_eq!((s.blocks[0].dependent, s.blocks[0].lines.len()), (6, 1), "the line that is whole is drawn");
    // Two points of one name.
    let s = solved(
        r#"<point id="4" name="B" type="single" x="3" y="0"/><point id="6" name="F" type="endLine" basePoint="1" angle="0" length="Line_A_B"/>"#,
    );
    assert_eq!(s.unsolved.len(), 1);
}

#[test]
fn angles_of_lines_run_from_0_to_360() {
    for (to, angle) in [("0;0", 0.0), ("60;0", 60.0), ("180;0", 180.0), ("300;0", 300.0), ("359;0", 359.0)] {
        let of = to.split(';').next().unwrap();
        // Half of the angle tells the two ways to write it apart.
        let s = solved(&format!(
            r#"<point id="4" name="D" type="endLine" basePoint="3" angle="{of}" length="5"/><point id="5" name="P" type="endLine" basePoint="1" angle="AngleLine_C_D/2" length="1"/>"#
        ));
        let half = (angle / 2.0_f64).to_radians();
        near(place(&s, "P"), (half.cos(), -half.sin()));
    }
}

// ---- Measures ----

const TABLE: &str = r#"<?xml version="1.0"?><smis><unit>cm</unit><notes/><body-measurements>
<m name="@Konstr_Bu" value="@Bu+@Zugabe" full_name="Konstruktion"/><m name="@Bu" value="90" full_name="Brustumfang" description="Notiz"/>
<m name="@Zugabe" value="(@Klasse==0)*2+(@Klasse==1)*(4+1,5)" full_name="Zugabe"/><m name="@Klasse" value="0" full_name="Klasse"/>
<m name="@Älg" value="" full_name="Ärmellänge"/><m name="@Rund" value="@Rund2+1"/><m name="@Rund2" value="@Rund"/><m name="@Falsch" value="@Bu+@Gibtsnicht"/>
</body-measurements></smis>"#;

#[test]
fn measures_are_worked_out_in_any_order() {
    let m = Measures::read_smis(TABLE).unwrap();
    let of = |name: &str| m.get(name).unwrap().value;
    assert_eq!((of("Konstr_Bu"), of("@Bu"), of("Zugabe")), (Some(92.0), Some(90.0), Some(2.0)));
    assert_eq!((of("Klasse"), m.get("Klasse").unwrap().given()), (Some(0.0), None), "0 is kept, but not given");
    assert_eq!((of("Älg"), of("Rund"), of("Rund2"), of("Falsch")), (None, None, None, None));
    assert_eq!((m.list[1].full_name.as_str(), m.list[1].note.as_str()), ("Brustumfang", "Notiz"));
    let troubles: Vec<&str> = m.troubles.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(troubles, ["Rund", "Rund2", "Falsch"], "an empty one is no mistake");
    assert!(m.troubles[2].1.to_string().contains("@Gibtsnicht"));
    for text in ["", "<smis>", "<pattern/>", "<smis><unit>Elle</unit></smis>"] {
        assert!(Measures::read_smis(text).is_err());
    }
}

/// A file with one point as far from the other as `formula` says.
fn far(unit: &str, variables: &[(&str, &str)], formula: &str) -> Recipe {
    let points = format!(
        r#"<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="endLine" basePoint="1" angle="0" length="{}"/><line id="3" firstPoint="1" secondPoint="2"/>"#,
        formula.replace('<', "&lt;")
    );
    Recipe::read(&file(unit, variables, &points, "")).unwrap()
}

fn width(s: &Solved) -> f64 {
    length(&s.blocks[0].lines[0].line)
}

#[test]
fn ten_centimetres_stay_ten_whatever_the_units() {
    for (unit, scale) in [("cm", 1.0), ("mm", 0.1), ("inch", 2.54)] {
        let r = far(unit, &[], "@Bu");
        for (table, of_table) in [("cm", 1.0), ("mm", 0.1), ("inch", 2.54)] {
            let text =
                format!(r#"<smis><unit>{table}</unit><body-measurements><m name="@Bu" value="{}"/></body-measurements></smis>"#, 10.0 / of_table);
            assert!((width(&r.solve(&Measures::read_smis(&text).unwrap()).unwrap()) - 10.0).abs() < 1e-9);
        }
        assert!((width(&r.solve(&Measures::from_rows([("Bu", "Brustumfang", Some(10.0))])).unwrap()) - 10.0).abs() < 1e-9);
        // A bare number is in the file's unit.
        assert!((width(&far(unit, &[], "10").solve(&Measures::default()).unwrap()) - 10.0 * scale).abs() < 1e-9);
    }
}

#[test]
fn variables_may_use_each_other() {
    let variables = [("#Weite", "#Halb*2+#Zugabe"), ("#Halb", "@Bu/2"), ("#Zugabe", "3"), ("#Kreis", "#Kreis+1"), ("#Egal", "@Nie*2")];
    let r = far("cm", &variables, "#Weite");
    assert_eq!(r.needs().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Bu"], "a measure of a variable that nothing uses is not needed");
    let s = r.solve(&Measures::from_rows([("@Bu", "", Some(80.0))])).unwrap();
    assert!((width(&s) - 83.0).abs() < 1e-9);
    let s = far("cm", &variables, "#Kreis").solve(&Measures::default()).unwrap();
    assert!(s.unsolved[0].fault.to_string().contains("#Kreis"));
}

#[test]
fn plain_numbers_of_the_file_can_be_given_anew() {
    let variables = [("#Weite", "@Bu/2+#Zugabe"), ("#Zugabe", " -0,5 "), ("#Mit", "0"), ("#Rechnung", "1+1"), ("#Egal", "9"), ("#Zugabe", "7")];
    let mut r = far("cm", &variables, "#Weite+#Rechnung+(#Mit>0?@Rl:0)");
    let own = |r: &Recipe| r.own_values().iter().map(|o| (o.name.clone(), o.value)).collect::<Vec<_>>();
    assert_eq!(own(&r), [("Zugabe".to_owned(), -0.5), ("Mit".into(), 0.0)], "neither a formula nor a number that nothing uses");
    let measures = Measures::from_rows([("Bu", "", Some(80.0)), ("Rl", "", None)]);
    assert!((width(&r.solve(&measures).unwrap()) - 41.5).abs() < 1e-9);
    r.set(&[("Zugabe".into(), 3.25)]).unwrap();
    assert!((width(&r.solve(&measures).unwrap()) - 45.25).abs() < 1e-9);
    assert_eq!(own(&r)[0].1, -0.5, "what the file has is still told");
    // Now the back length counts, and it is missing.
    r.set(&[("Mit".into(), 1.0)]).unwrap();
    let Err(RecipeError::Missing(missing)) = r.solve(&measures) else { panic!("the back length is not missed") };
    assert_eq!(missing[0].name, "Rl");
    for (name, value) in [("Rechnung", 1.0), ("Weite", 1.0), ("Egal", 1.0), ("Zugabe", f64::NAN)] {
        assert_eq!(r.set(&[(name.into(), value)]), Err(RecipeError::NoValue(name.into())));
    }
}

/// What the file says about a number comes with it.
#[test]
fn a_number_of_the_file_has_its_description() {
    let text = file("cm", &[("#Zugabe", "3")], r##"<point id="1" name="A" type="single" x="#Zugabe" y="0"/>"##, "")
        .replace(r#"formula="3""#, r#"formula="3" description=" Zugabe zur Weite (2 bis 4) ""#);
    assert_eq!(Recipe::read(&text).unwrap().own_values()[0].description, "Zugabe zur Weite (2 bis 4)");
}

#[test]
fn an_empty_measure_with_a_value_of_the_file_is_replaced_and_told() {
    let own = [("#Bu", "(@Bu>0)*@Bu+(@Bu<=0)*84"), ("#KBu", "(@Bu>0)*@KBu+(@Bu<=0)*91"), ("#Weg", "@Fw>0?@Fw/2:17")];
    let r = far("mm", &own, "#Bu+#KBu+#Weg+@Rl");
    let needs: Vec<(&str, bool)> = r.needs().iter().map(|n| (n.name.as_str(), n.substitute)).collect();
    assert_eq!(needs, [("Bu", true), ("KBu", false), ("Fw", true), ("Rl", false)]);
    // Everything there: nothing is replaced. The table is in centimetres, the file in millimetres.
    let all = Measures::from_rows([("Bu", "", Some(8.0)), ("KBu", "", Some(8.8)), ("Fw", "", Some(4.0)), ("Rl", "", Some(1.0))]);
    let s = r.solve(&all).unwrap();
    assert!(s.replaced.is_empty() && (width(&s) - 19.8).abs() < 1e-9, "{:?}", s.replaced);
    // The empty one takes the one that hangs on it along.
    for empty in [None, Some(0.0)] {
        let s = r.solve(&Measures::from_rows([("Bu", "Brust", empty), ("Fw", "", empty), ("Rl", "", Some(1.0))])).unwrap();
        assert!((width(&s) - (8.4 + 9.1 + 1.7 + 1.0)).abs() < 1e-9);
        let told: Vec<(&str, Option<f64>)> = s.replaced.iter().map(|r| (r.name.as_str(), r.value.map(|v| (v * 1e6).round() / 1e6))).collect();
        assert_eq!(told, [("Bu", Some(8.4)), ("KBu", Some(9.1)), ("Fw", None)], "in the unit of the table");
        assert_eq!(s.replaced[0].full_name, "Brust");
    }
}

#[test]
fn a_missing_measure_stops_the_file_and_is_named() {
    let r = far("cm", &[("#Rest", "max(0;(@Bu-@Tu)/2)")], "#Rest+@Rl+max(@Lg;5)");
    let Err(RecipeError::Missing(missing)) = r.solve(&Measures::from_rows([("Tu", "Taillenumfang", None), ("Rl", "Rückenlänge", Some(0.0))]))
    else {
        panic!("the measures are missing")
    };
    // The waist makes no difference as long as the bust is missing, but it is asked for in one go.
    let mut names: Vec<&str> = missing.iter().map(|m| m.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Bu", "Lg", "Rl", "Tu"]);
    let told = RecipeError::Missing(missing).to_string();
    assert!(told.contains("Rl (Rückenlänge)") && told.contains("Bu"), "{told}");
}

#[test]
fn a_measure_made_of_empty_ones_is_missing_too() {
    let table = |back: &str, more: &str| {
        let text = format!(
            r#"<smis><unit>cm</unit><body-measurements><m name="@Rb" value="{back}" full_name="Rückenbreite"/><m name="@Mehr" value="{more}"/>
<m name="@Klasse" value="1"/><m name="@Zugabe" value="@Klasse+0.5"/><m name="@KRb" value="@Rb+@Mehr+@Zugabe" full_name="Mit Zugabe"/></body-measurements></smis>"#
        );
        Measures::read_smis(&text).unwrap()
    };
    let r = far("cm", &[], "@KRb");
    let s = r.solve(&table("17", "1")).unwrap();
    assert!((width(&s) - 19.5).abs() < 1e-9 && s.doubts.is_empty());
    // Nothing but the ease is no back width.
    let Err(RecipeError::Missing(missing)) = r.solve(&table("0", "0")) else { panic!("the back width is missing") };
    assert_eq!(missing.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Rb", "Mehr"]);
    // One empty part may be meant, and is told.
    let s = r.solve(&table("17", "0")).unwrap();
    assert!((width(&s) - 18.5).abs() < 1e-9);
    assert_eq!((s.doubts[0].name.as_str(), s.doubts[0].empty.as_slice()), ("KRb", ["Mehr".to_owned()].as_slice()));
}

// ---- Whole blocks ----

/// A front with a curved armhole that hangs on two measures, and the piece the file takes from it.
fn front() -> String {
    let points = r##"<point id="1" name="A" type="single" x="0" y="0"/>
<point id="2" name="B" type="endLine" basePoint="1" angle="0" length="#Breit" lineType="solidLine"/>
<point id="3" name="C" type="endLine" basePoint="1" angle="270" length="@Lang"/><point id="4" name="D" type="intersectXY" firstPoint="2" secondPoint="3"/>
<point id="5" name="E" type="alongLine" firstPoint="2" secondPoint="4" length="CurrentLength/3"/>
<line id="6" firstPoint="1" secondPoint="3" lineType="solidLine"/><line id="7" firstPoint="3" secondPoint="4" lineType="solidLine"/>
<line id="8" firstPoint="4" secondPoint="5" lineType="solidLine"/><line id="13" firstPoint="1" secondPoint="4" lineType="dashLine"/>
<point id="9" name="S" type="alongLine" firstPoint="1" secondPoint="2" length="CurrentLength*0.7"/>
<line id="10" firstPoint="1" secondPoint="9" lineType="none"/>
<spline id="11" type="simpleInteractive" point1="9" point4="5" angle1="270" angle2="180" length1="Line_B_E/2" length2="Line_S_B/2" penStyle="solidLine"/>
<point id="12" name="N" type="cutSpline" spline="11" length="CurrentLength/2"/>"##;
    let rest = r#"<modeling><point id="31" idObject="1" type="modeling"/><point id="32" idObject="9" type="modeling"/><spline id="33" idObject="11" type="modelingSpline"/>
<point id="34" idObject="12" type="modeling"/><point id="35" idObject="5" type="modeling"/><point id="36" idObject="4" type="modeling"/><point id="37" idObject="3" type="modeling"/></modeling>
<pieces><piece id="40" name="Vorne"><nodes><node type="NodePoint" idObject="31"/><node type="NodePoint" idObject="32"/><node type="NodeSpline" idObject="33" reverse="0"/>
<node type="NodePoint" idObject="34" notch="true"/><node type="NodeSpline" idObject="33" reverse="0"/><node type="NodePoint" idObject="35"/><node type="NodePoint" idObject="36"/>
<node type="NodePoint" idObject="37"/></nodes></piece></pieces>"#;
    file("cm", &[("#Breit", "@Bu/4")], points, rest)
}

#[test]
fn a_block_and_its_piece_follow_the_measures() {
    let r = Recipe::read(&front()).unwrap();
    assert!(r.is_parametric());
    assert_eq!((r.blocks.as_slice(), r.description.as_str(), r.notes.as_str()), (["Probe".to_owned()].as_slice(), "Eine Probe", "Notiz"));
    assert_eq!(r.measures.as_deref(), Some("Masse/probe.smis"));
    let mut last = 0.0;
    for size in [0.6, 1.0, 1.5] {
        let (wide, long) = (22.0 * size, 40.0 * size);
        let s = r.solve(&Measures::from_rows([("Bu", "", Some(4.0 * wide)), ("Lang", "", Some(long))])).unwrap();
        let b = &s.blocks[0];
        assert_eq!((b.dependent, b.untold, b.pieces.len(), s.unsolved.len()), (0, 0, 1, 0));
        let piece = &b.pieces[0];
        assert!(piece.outline.closed && !schnitt_kern::shape::crosses_itself(&piece.outline));
        // The armhole takes something off the rectangle, but not all of its corner.
        let corner = 0.3 * wide * long / 3.0;
        assert!(area(&piece.outline) < wide * long && area(&piece.outline) > wide * long - corner);
        assert!(area(&piece.outline) > last);
        last = area(&piece.outline);
        assert!(piece.notches.len() == 1 && piece.outline.nearest(piece.notches[0]).unwrap().distance < 1e-6);
        // The dress block's way: tidied, its lines enclose the piece.
        let mut tidied = b.clone();
        assert_eq!((tidied.tidy().doubles, tidied.lines.len()), (0, 5));
    }
}

#[test]
fn an_independent_file_stays_as_it_is_read() {
    let text = file(
        "mm",
        &[("#Rest", "3")],
        &format!(
            r#"{POINTS}<line id="4" firstPoint="1" secondPoint="3" lineType="dashLine"/><arc id="5" type="simple" center="1" radius="4" angle1="0" angle2="90"/>"#
        ),
        "",
    );
    let r = Recipe::read(&text).unwrap();
    assert!(!r.is_parametric() && r.needs().is_empty());
    assert_eq!(r.solve(&Measures::default()).unwrap().blocks, block::read(&text).unwrap());
}

// ---- Hostile input ----

#[test]
fn formulas_that_nest_or_run_on_are_refused_or_worked_out() {
    let deep = |open: &str, close: &str, n: usize| format!("{}1{}", open.repeat(n), close.repeat(n));
    for (open, close) in [("(", ")"), ("sqrt(", ")"), ("-", ""), ("1?", ":0"), ("0?0:", ""), ("1^", ""), ("!", ""), ("1+(", ")"), ("0||(", ")")] {
        assert!(value(&deep(open, close, 20)).is_ok(), "{open}");
        assert!(value(&deep(open, close, 600)).is_err(), "{open}");
        assert!(value(&deep(open, close, 1_000_000)).is_err(), "{open}");
    }
    assert_eq!(value(&format!("1{}", "+1".repeat(1500))), Ok(1501.0));
    assert!(value(&"9".repeat(3000)).is_err() && value(&"a".repeat(3000)).is_err());
}

#[test]
fn long_chains_of_variables_and_measures_come_to_an_end() {
    let n = 1500;
    let names: Vec<(String, String)> = (0..n).map(|i| (format!("#v{i}"), format!("#v{}+1", i + 1))).chain([(format!("#v{n}"), "1".into())]).collect();
    let chain: Vec<(&str, &str)> = names.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let s = far("cm", &chain, "#v0").solve(&Measures::default()).unwrap();
    assert!((width(&s) - f64::from(n + 1)).abs() < 1e-6);
    let ring = &chain[..chain.len() - 1];
    let ring: Vec<(&str, &str)> = ring.iter().copied().chain([(names[1500].0.as_str(), "#v0")]).collect();
    assert_eq!(far("cm", &ring, "#v0").solve(&Measures::default()).unwrap().unsolved.len(), 2, "the point and the line to it");
}

#[test]
fn far_or_senseless_values_are_told() {
    for length in ["1e9", "1/0", "10^300", "tanD(90)", "", "Line_A_A_A", "AngleLine_A_A", "Line_", "CurrentLength", "@", "#"] {
        let r = Recipe::read(&file(
            "cm",
            &[],
            &format!(r#"{POINTS}<point id="9" name="P" type="endLine" basePoint="1" angle="0" length="{length}"/>"#),
            "",
        ))
        .unwrap();
        match r.solve(&Measures::default()) {
            Ok(s) => assert_eq!(s.unsolved.len(), 1, "{length}"),
            Err(e) => assert!(matches!(e, RecipeError::Missing(_)), "{length}"),
        }
    }
}

fn piece_of_formula() -> impl Strategy<Value = String> {
    let words = [
        "1",
        "2,5",
        "@Bu",
        "@Älg",
        "#a",
        "#b",
        "Line_A_B",
        "AngleLine_B_A",
        "Spl_A_B",
        "(",
        ")",
        "+",
        "-",
        "*",
        "/",
        "^",
        "?",
        ":",
        ";",
        "&&",
        "||",
        "<",
        ">=",
        "==",
        "!",
        "max(",
        "sqrt(",
        "asinD(",
        " ",
        "é",
        "\u{308}",
        "_",
    ];
    prop::collection::vec(prop::sample::select(words.to_vec()), 0..14).prop_map(|w| w.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 300, ..ProptestConfig::default() })]

    #[test]
    fn any_text_is_a_formula_or_a_mistake(text in ".{0,60}", words in piece_of_formula()) {
        for t in [text, words] {
            if let Ok(v) = value(&t) {
                prop_assert!(v.is_finite());
            }
        }
    }

    #[test]
    fn any_file_is_worked_out_or_told(
        formulas in prop::collection::vec(piece_of_formula(), 6),
        kinds in prop::collection::vec(0_usize..24, 1..12),
        ids in prop::collection::vec(1_usize..18, 12),
        bust in prop::option::of(-200.0..200.0),
    ) {
        const KINDS: [&str; 24] = [
            "point endLine", "point alongLine", "point normal", "point bisector", "point shoulder", "point height", "point triangle", "point lineIntersect",
            "point lineIntersectAxis", "point intersectXY", "point curveIntersectAxis", "point cutSpline", "point cutSplinePath", "point cutArc", "point pointOfContact",
            "point pointOfIntersectionCircles", "spline simpleInteractive", "spline cubicBezier", "arc simple", "arc arcWithLength", "elArc simple",
            "operation rotation", "operation flippingByLine", "point unknown",
        ];
        let escape = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
        let mut drawing = POINTS.to_owned() + CURVES;
        for (i, kind) in kinds.iter().enumerate() {
            let (tag, kind) = KINDS[*kind].split_once(' ').unwrap();
            let id = |k: usize| ids[(i + k) % ids.len()];
            let f = |k: usize| escape(&formulas[(i + k) % formulas.len()]);
            let refs: String = [
                "basePoint", "firstPoint", "secondPoint", "thirdPoint", "p1Line", "p2Line", "pShoulder", "axisP1", "axisP2", "p1Line1", "p2Line1", "p1Line2", "p2Line2",
                "curve", "spline", "splinePath", "arc", "center", "c1Center", "c2Center", "point1", "point2", "point3", "point4",
            ].iter().enumerate().map(|(k, n)| format!(r#" {n}="{}""#, id(k))).collect();
            let numbers: String = ["length", "angle", "radius", "angle1", "angle2", "length1", "length2", "radius1", "radius2", "c1Radius", "c2Radius"]
                .iter().enumerate().map(|(k, n)| format!(r#" {n}="{}""#, f(k))).collect();
            drawing += &format!(
                r#"<{tag} id="{}" name="P{i}" type="{kind}" crossPoint="1"{refs}{numbers}><source><item idObject="{}"/></source><destination><item idObject="{}"/></destination></{tag}>"#,
                12 + i, id(0), 30 + i
            );
        }
        let text = file("cm", &[("#a", &formulas[0].replace('&', "&amp;")), ("#b", &formulas[1].replace('&', "&amp;"))], &drawing, "");
        let r = Recipe::read(&text).unwrap();
        if let Ok(s) = r.solve(&Measures::from_rows([("Bu", "", bust), ("Älg", "", Some(3.0))])) {
            prop_assert_eq!(s.blocks[0].dependent, s.unsolved.len());
            let ends = s.blocks[0].lines.iter().flat_map(|l| &l.line.nodes).map(|n| n.p);
            prop_assert!(ends.chain(s.blocks[0].labels.iter().map(|l| l.point)).all(|p| p.is_finite()));
        }
    }

    #[test]
    fn damaged_files_do_no_harm(from in 0_usize..3000, long in 0_usize..60, with in ".{0,8}") {
        for (whole, table) in [(front(), false), (TABLE.to_owned(), true)] {
            let cut = |i: usize| (0..=i.min(whole.len())).rev().find(|k| whole.is_char_boundary(*k)).unwrap_or(0);
            let text = format!("{}{with}{}", &whole[..cut(from)], &whole[cut(from + long)..]);
            if table {
                let _ = Measures::read_smis(&text);
            } else if let Ok(r) = Recipe::read(&text) {
                let _ = r.solve(&Measures::from_rows([("Bu", "", Some(88.0)), ("Lang", "", Some(40.0))]));
            }
        }
    }
}
