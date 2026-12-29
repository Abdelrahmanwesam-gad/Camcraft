//! #9758: the name dialog of View > Save current setup... keeps its way (a saved name is
//! replaced with no question) and says so: its button reads "Replace" while the typed name is
//! saved already, and "Save" for each other name.
//! Gate map: covers ui::egui_app::panel_setups.
//! Provenance: our own tests over our own dialog; no vendor material.

use super::super::panel_setups::{harness_with_store, store};
use super::*;

fn is_on(h: &H, word: &str) -> Option<bool> {
    h.query_by_role_and_label(Role::Button, word).map(|b| !b.accesskit_node().is_disabled())
}

#[test]
fn the_name_dialog_says_replace_while_the_typed_name_is_saved() {
    let mut h = harness_with_store(store("replace-word"));
    h.run();
    let type_name = |h: &mut H, name: &str| {
        h.state_mut().state.setup_name_draft = name.to_owned();
        h.run_steps(2);
    };
    pick(&mut h, panes::SAVE_SETUP);
    assert!(h.state().state.panel_setups_open, "the row opens the dialog");
    type_name(&mut h, "");
    assert_eq!((is_on(&h, "Save"), is_on(&h, "Replace")), (Some(false), None), "no name: Save is off");
    type_name(&mut h, "Bench");
    assert_eq!((is_on(&h, "Save"), is_on(&h, "Replace")), (Some(true), None), "a new name: Save");
    h.get_by_role_and_label(Role::Button, "Save").click();
    h.run_steps(3);
    assert_eq!(h.state().state.panel_setups.setups.len(), 1, "one setup saved");
    pick(&mut h, panes::SAVE_SETUP);
    for (typed, replaces) in [("Bench", true), ("  Bench ", true), ("Bench2", false), ("bench", false), ("", false)] {
        type_name(&mut h, typed);
        let (save, replace) = (is_on(&h, "Save"), is_on(&h, "Replace"));
        if replaces {
            assert_eq!((save, replace), (None, Some(true)), "{typed:?} is saved: the button says Replace");
        } else {
            assert!(save.is_some() && replace.is_none(), "{typed:?} is not saved: the button says Save");
        }
    }
    type_name(&mut h, "Bench");
    h.get_by_role_and_label(Role::Button, "Replace").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.panel_setups.setups.len(), 1, "the name is saved once");
    assert_eq!(&*st.status, "panel setup 'Bench' saved", "replaced with no question");
    assert!(!st.panel_setups_open, "the dialog closes");
}
