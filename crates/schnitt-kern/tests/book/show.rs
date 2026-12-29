//! Draws what a function made, to look at it: `SCHNITT_SHOW=<folder>` writes an SVG file for each call.

use kurbo::{Rect, Shape};
use schnitt_kern::Line;
use schnitt_kern::book::{Input, Look, Outcome};

/// The clicked pieces in grey, what became of them in blue, the new parts in red beside them.
#[allow(dead_code)]
pub fn show(name: &str, input: &Input, made: &Outcome) {
    let Ok(folder) = std::env::var("SCHNITT_SHOW") else { return };
    let (mut body, mut all) = (String::new(), None::<Rect>);
    let mut draw = |line: &Line, dx: f64, style: &str| {
        let path = line.turned(kurbo::Affine::translate((dx, 0.0))).to_path();
        let b = path.bounding_box();
        all = Some(all.map_or(b, |a| a.union(b)));
        body += &format!("<path d=\"{}\" {style}/>\n", path.to_svg());
        b
    };
    let style = |look: Look| match look {
        Look::Plain => "fill=\"none\" stroke=\"#333\" stroke-width=\"0.12\"",
        Look::Fold => "fill=\"none\" stroke=\"#0a0\" stroke-width=\"0.12\" stroke-dasharray=\"1 .5\"",
        Look::Help => "fill=\"none\" stroke=\"#999\" stroke-width=\"0.1\" stroke-dasharray=\".4 .4\"",
        Look::Cut => "fill=\"none\" stroke=\"#c0c\" stroke-width=\"0.15\"",
        Look::Arrow => "fill=\"none\" stroke=\"#e80\" stroke-width=\"0.12\"",
    };
    let (mut right, mut texts) = (0.0_f64, vec![]);
    for (i, g) in input.pieces.iter().enumerate() {
        let b = g.piece.outline.to_path().bounding_box();
        let dx = if i == 0 { 0.0 } else { right + 4.0 - b.x0 };
        draw(&g.piece.outline, dx, "fill=\"#eee\" stroke=\"#888\" stroke-width=\"0.1\"");
        g.piece.inner.iter().for_each(|l| {
            let _ = draw(l, dx, "fill=\"none\" stroke=\"#aaa\" stroke-width=\"0.08\"");
        });
        let mut wide = b.x1;
        for c in made.changes.iter().filter(|c| c.piece == i) {
            if let Some(l) = &c.outline {
                wide = wide.max(draw(l, dx, "fill=\"#cfe3ff\" fill-opacity=\"0.5\" stroke=\"#06c\" stroke-width=\"0.18\"").x1 - dx);
            }
            c.inner.iter().flatten().for_each(|l| {
                let _ = draw(&l.line, dx, "fill=\"none\" stroke=\"#06c\" stroke-width=\"0.08\"");
            });
            c.lines.iter().for_each(|l| {
                let _ = draw(&l.line, dx, style(l.look));
            });
            c.notches.iter().for_each(|p| texts.push((p.x + dx, p.y, "+".to_owned())));
        }
        right = wide + dx;
    }
    for p in &made.parts {
        let b = p.outline.to_path().bounding_box();
        let dx = right + 4.0 - b.x0;
        draw(&p.outline, dx, "fill=\"#ffe3dc\" stroke=\"#c20\" stroke-width=\"0.18\"");
        p.lines.iter().for_each(|l| {
            let _ = draw(&l.line, dx, style(l.look));
        });
        p.notches.iter().for_each(|n| texts.push((n.x + dx, n.y, "+".to_owned())));
        let fold = if p.fold { " im Bruch" } else { "" };
        texts.push((b.x0 + dx, b.y0 - 0.6, format!("{} {}x{fold}", p.name, p.count)));
        if let Some((at, way)) = p.grain {
            draw(&Line::polyline([at - way * 3.0, at + way * 3.0]), dx, style(Look::Arrow));
        }
        right = b.x1 + dx;
    }
    let mut b = all.unwrap_or_default().inflate(3.0, 3.0);
    let says = made.says.iter().map(|s| format!("{} = {:.3}", s.label, s.value)).chain(made.notes.iter().map(|n| format!("! {n}")));
    for (i, s) in says.enumerate() {
        texts.push((b.x0 + 1.0, b.y1 + 1.6 * i as f64, s));
    }
    b.y1 += 1.6 * (made.says.len() + made.notes.len()) as f64;
    for (x, y, s) in texts {
        body += &format!(
            "<text x=\"{x}\" y=\"{y}\" font-size=\"1.3\" font-family=\"sans-serif\">{}</text>\n",
            s.replace('&', "&amp;").replace('<', "&lt;")
        );
    }
    let head = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\"><rect x=\"-900\" y=\"-900\" width=\"5000\" height=\"3000\" fill=\"white\"/>\n",
        b.x0,
        b.y0,
        b.width(),
        b.height(),
        b.width() * 12.0,
        b.height() * 12.0
    );
    std::fs::write(format!("{folder}/{name}.svg"), format!("{head}{body}</svg>")).unwrap();
}
