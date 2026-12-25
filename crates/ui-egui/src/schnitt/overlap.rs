//! Where the halves of an unfolded piece lie on each other: marked on the canvas, whatever the tool, until
//! the outline is corrected. Nothing is drawn into the document for it.

use craft_geom::kurbo::BezPath;
use vectorcraft_tools::Overlay;
use vectorcraft_tools::schnitt::bridge;

use crate::VectorcraftApp;

const BAD: [u8; 3] = [200, 30, 30];

/// The marks over the art.
pub(crate) fn marks(app: &VectorcraftApp) -> Vec<Overlay> {
    let Some(st) = app.session.active() else { return vec![] };
    let mut out = vec![];
    st.doc.walk(|n| {
        if !n.visible || bridge::data(n, bridge::DOUBLED).is_none() {
            return;
        }
        let rows = bridge::doubled(n);
        let Some(first) = rows.first().and_then(|r| r.get(r.len() / 2)).copied() else { return };
        for row in rows {
            let mut path = BezPath::new();
            for (i, p) in row.into_iter().enumerate() {
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
            out.push(Overlay::Path { path, color: BAD, width: 3.5, dashed: false });
        }
        // The words say it where the colour alone would not.
        out.push(Overlay::Measure { p: first, text: tl!("The halves lie on each other here").to_owned() });
    });
    out
}
