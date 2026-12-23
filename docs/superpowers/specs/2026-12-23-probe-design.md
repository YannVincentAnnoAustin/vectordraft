# Probe: „Schneiden und Drehen“ (approved 2026-12-23)

Short form of the approved concept, so that it travels with the code. No book pages, basic blocks or measurements here.

- The app is an own, private program built on VectorCraft v0.27.0 (`afcec8a0`). Working name VectorDraft, own bundle id, no ArtCraft/VectorCraft branding, licence texts and NOTICE kept.
- Schnitt › Testschnitt einfügen adds an invented front piece: shoulder dart, bust line, waist line and a 10 × 10 cm control square. It makes a centimetre document if none is open.
- Tool „Schneiden und Drehen“: drag from any place on the edge to a dart tip (both ends snap). The part that will turn is highlighted, the smaller one first; „Andere Seite“ switches. A click on the part closes the old dart completely; a drag turns it live and catches briefly at „genau zu“ (⌥: no catching). cm (opening of the new dart at the edge, as a chord) or percent (100 % = old dart closed) can be typed, more than 100 % too. Enter or „Fertig“ keeps it, Esc puts everything back, one undo step.
- Exactly closed: one closed outline, the old dart leaves one deletable line. Partly closed: both legs stay, one form that touches at the tip. Legs of unequal length still turn; the step stays and is shown in mm. No dart: the line runs from edge to edge and turns around its end. A line that ends inside the piece or crosses the outline does nothing and says why.
- Lines inside the piece belong to it: they are cut and turn along.
- Pass: control square in app, SVG and PDF within 0.1 mm; every seam length within 0.1 mm; both new legs equal within 0.1 mm; area of the turned part and of the rest each within 0.1 cm²; 50, 100 and 120 % stay closed; save and reopen unchanged; undo and redo exact; less than 5 ms per frame; extra shapes: one without a dart, one with unequal legs. Everything is operated once with real pointer events in the window.
- Not in the probe: „Neu“, basic blocks, steps, seams, sleeves, tabs, seam allowance.
