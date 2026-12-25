use super::super::body;
use super::*;
use crate::tests::panel_harness::Panel;
use craft::ui::contract::Role;

/// The test piece with the Pocket tool set to `kind`.
fn panel(kind: Kind) -> Panel {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": ID })).unwrap();
    app.run("tool.setOption", json!({ "tool": ID, "values": { "kind": kind.key() } })).unwrap();
    let mut panel = Panel::new(app, body);
    panel.frame();
    panel
}

/// Each kind shows its own parts, and the measures of those that are ticked.
#[test]
fn a_kind_of_pocket_shows_its_own_fields() {
    for kind in Kind::ALL {
        let panel = panel(kind);
        assert_eq!(panel.value_role("Kind of Pocket", Role::COMBO_BOX).as_deref(), Some(kind_name(kind)));
        for tick in Tick::ALL {
            assert_eq!(panel.shows(tick_name(tick)), kind.ticks().iter().any(|(t, _)| *t == tick), "{kind:?} {tick:?}");
        }
        let set = schnitt_kern::pocket::Settings::of(kind);
        for field in Field::ALL {
            assert_eq!(panel.shows(field_name(kind, field)), set.fields().any(|(f, _)| f == field), "{kind:?} {field:?}");
        }
        assert_eq!(panel.shows("Draw Pocket"), !kind.is_drawn(), "{kind:?}");
    }
}

#[test]
fn the_list_chooses_the_kind_and_a_tick_brings_its_measure() {
    let mut panel = panel(Kind::Welt);
    panel.click_role("Kind of Pocket", Role::COMBO_BOX);
    panel.click(kind_name(Kind::Slant));
    panel.frame();
    assert_eq!(panel.app().session.tool_options()["kind"], "slant");
    let width = field_name(Kind::Slant, Field::FacingWidth);
    assert!(!panel.shows(width));
    panel.click_role(tick_name(Tick::Facing), Role::CHECK_BOX);
    panel.frame();
    assert!(panel.shows(width));
    assert_eq!(panel.ctx().memory(|m| m.focused()), None, "Enter would change the tick again");
}

#[test]
fn every_text_has_a_german_translation() {
    let de = include_str!("../../i18n/de.tsv");
    let mut texts = vec!["Kind of Pocket", "Draw Pocket", "Clear Selection", "Length of the opening: {n} cm", "Pocket"];
    for kind in Kind::ALL {
        texts.push(kind_name(kind));
        texts.extend(kind.fields().iter().map(|(f, ..)| field_name(kind, *f)));
        texts.extend(kind.ticks().iter().map(|(t, _)| tick_name(*t)));
        texts.extend([json!({}), json!({ "first": true }), json!({ "placed": true })].map(|o| hint(kind, &o)));
    }
    for text in texts {
        assert!(de.contains(&format!("\n\t{text}\t")), "{text}");
    }
    use schnitt_kern::pocket::{PocketError as E, STANDS_OUT};
    use vectorcraft_tools::schnitt::pocket::{NO_SEAM, NO_WAIST};
    let errors =
        [E::Measures, E::NoOutline, E::NoCorner, E::OnDart, E::SeamTooShort, E::Leaves, E::ThroughDart, E::DartInBag, E::Shallow, E::Bag, E::TurnIn];
    for text in errors.map(|e| e.to_string()).into_iter().chain([STANDS_OUT, NO_SEAM, NO_WAIST].map(str::to_owned)) {
        assert!(de.contains(&format!("\n@msg\t{text}\t")), "{text}");
    }
}
