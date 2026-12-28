//! The hold of a hole list that is not on its new Source: where it must not
//! come, each door that gives a Source, the way out of it, and the project file.
//! Gate map: covers ui::op_draft, app::commands::operation.
//! Provenance: our own page law; the hole centres are by hand.

use camcraft_app::commands::turn_places::ELSEWHERE;
use camcraft_app::commands::{CreateOperation, DuplicateModel, EditOperationLinks, EditOperationParams, MoveModel, SetOperationGeometry};
use camcraft_app::geometry::{Point3, feature};
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::{model, project};

use super::new_source::{A, edit, frames, job, note, places, plate, post};
use super::{live, open};
use crate::state::{CommandKind, State};

fn waits(st: &State) -> bool {
    note(st).iter().any(|s| s == ELSEWHERE)
}

fn entity(name: &str) -> SrcRef {
    SrcRef::Entity(name.into())
}

/// All edge chains of a body.
fn picks(st: &State, name: &str) -> Vec<GeoSel> {
    let f = model::features_of(&st.world, &model::find_by_name(&st.world, name).unwrap()).unwrap();
    feature::chains(&f).into_iter().map(|c| GeoSel { entity: name.into(), feature: FeatureSel::Chain(c.id) }).collect()
}

fn away() -> State {
    job(OpType::Drill, plate(A, (0.0, 40.0)))
}

/// The pending list and the stored one, on a Source that has the same holes at
/// the same places: a copy, the body itself by its edges, the whole stock, and
/// plate A again.
#[test]
fn no_hold_where_the_holes_are_on_the_source() {
    for pending in [true, false] {
        for to in ["copy", "edges", "stock", "back"] {
            let mut st = away();
            let copy = DuplicateModel::new(&st.world, "A", None).unwrap();
            let name = copy.name().to_owned();
            st.history.execute(&st.world, copy);
            frames(&mut st, 1);
            if pending {
                edit(OpType::Drill, &mut st.op_ui.params);
            }
            let src = match to {
                "copy" => entity(&name),
                "edges" => SrcRef::Selection(picks(&st, "A")),
                "stock" => SrcRef::Stock,
                _ => {
                    st.op_ui.set_src(&entity("B"));
                    frames(&mut st, 1);
                    entity("A")
                }
            };
            st.op_ui.set_src(&src);
            st.apply_operation_params("Cut");
            frames(&mut st, 1);
            assert_eq!(live(&st, "Cut").src, src, "{to}");
            assert!(!waits(&st) && !st.status.contains(ELSEWHERE), "{to}, pending {pending}: {}", *st.status);
            let want = if pending { "POST [(15.0, 3.0)]" } else { "POST [(-15.0, -3.0), (15.0, 3.0)]" };
            assert_eq!(post(&mut st), want, "{to}, pending {pending}");
        }
    }
}

/// A drawing with the same two circles, and one with none: the holes of a drawing
/// are not recognised, so no list is judged on it, and it posts as before.
#[test]
fn a_drawing_as_the_source_is_not_judged() {
    let circle = |x: i32, y: i32| format!("0\nCIRCLE\n8\n0\n10\n{x}\n20\n{y}\n40\n4\n");
    for body in [format!("{}{}", circle(-15, -3), circle(15, 3)), circle(0, 0)] {
        let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n");
        let mut st = away();
        let drawing = camcraft_app::commands::ImportDxf::from_bytes(&st.world, Some("Setup1"), "H.dxf", dxf.as_bytes(), &Default::default()).unwrap();
        st.history.execute(&st.world, drawing);
        frames(&mut st, 1);
        st.op_ui.set_src(&entity("H"));
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        assert!(note(&st).is_empty(), "{:?}: {}", note(&st), *st.status);
    }
}

/// A copy that stands elsewhere is another place.
#[test]
fn a_copy_that_was_moved_is_another_source() {
    let mut st = away();
    let copy = DuplicateModel::new(&st.world, "A", None).unwrap();
    let name = copy.name().to_owned();
    st.history.execute(&st.world, copy);
    let to = Location { pos: Point3::new(0.0, -50.0, 0.0), ..Default::default() };
    let go = MoveModel::new(&st.world, &name, to).unwrap();
    st.history.execute(&st.world, go);
    frames(&mut st, 1);
    st.op_ui.set_src(&entity(&name));
    st.apply_operation_params("Cut");
    frames(&mut st, 1);
    assert!(waits(&st), "{}", *st.status);
}

/// Each command that gives a stored operation another Source, forward and back.
#[test]
fn each_door_of_a_source_asks_and_undo_takes_the_note_away() {
    type Door = fn(&mut State);
    let doors: [(&str, Door); 3] = [
        ("link", |st| st.history.execute(&st.world, EditOperationLinks::new(&st.world, "Cut", None, Some(entity("B"))).unwrap())),
        ("picks", |st| st.history.execute(&st.world, SetOperationGeometry::new(&st.world, "Cut", picks(st, "B")).unwrap())),
        ("parameters", |st| st.history.execute(&st.world, EditOperationParams::with_source(&st.world, "Cut", live(st, "Cut").params, entity("B")).unwrap())),
    ];
    for (name, door) in doors {
        let mut st = away();
        let before = live(&st, "Cut");
        door(&mut st);
        for (step, want) in [("done", true), ("undone", false), ("again", true)] {
            match step {
                "undone" => assert!(st.history.undo(&st.world)),
                "again" => assert!(st.history.redo(&st.world)),
                _ => {}
            }
            assert_eq!(waits(&st), want, "{name} {step}");
            assert_eq!(live(&st, "Cut").src == before.src, !want, "{name} {step}");
        }
        frames(&mut st, 1);
        let program = post(&mut st);
        assert!(program.starts_with("STOP Cut: ") && program.contains("Detect holes"), "{name}: {program}");
    }
}

/// The way out: "Detect holes", or a list that is on the new Source, or the
/// user's own word. A feed is none. Undo and redo bring each state back.
#[test]
fn a_new_list_on_the_new_source_ends_the_wait() {
    for way in ["detect", "list", "confirm"] {
        let mut st = away();
        edit(OpType::Drill, &mut st.op_ui.params);
        st.op_ui.set_src(&entity("B"));
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        assert!(waits(&st) && st.status.contains(ELSEWHERE), "{}", *st.status);
        let OpParams::Drill { plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
        *plunge_feed = 137.0;
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        assert!(waits(&st), "a feed is no new pick");
        let want: &[(f64, f64)] = match way {
            "detect" => {
                st.detect_holes("Cut");
                &[(-15.0, 37.0), (15.0, 43.0)]
            }
            "list" => {
                let found = operation::holes_of(&st.world, Some("Setup1"), &entity("B")).unwrap();
                let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
                *holes = found.into_iter().filter(|h| h.xy.x > 0.0).collect();
                st.apply_operation_params("Cut");
                &[(15.0, 43.0)]
            }
            _ => {
                let word = camcraft_app::commands::MarkOperationReviewed::new(&st.world, "Cut").unwrap();
                st.history.execute(&st.world, word);
                st.doc_version += 1;
                &[(15.0, 3.0)]
            }
        };
        frames(&mut st, 1);
        let mut at = places(&live(&st, "Cut").params);
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!((at.as_slice(), waits(&st)), (want, false), "{way}");
        // The new list, the feed, the Source: back, and forward again.
        for (back, left) in [(true, true), (true, true), (true, false), (false, true), (false, true), (false, false)] {
            st.run(if back { CommandKind::Undo } else { CommandKind::Redo });
            frames(&mut st, 1);
            assert_eq!(waits(&st), left, "{way}, back {back}: {}", *st.status);
        }
        let program = post(&mut st);
        assert!(program.starts_with("POST"), "{way}: {program}");
    }
}

/// A Drill, a Bore and a Thread have a hole list; a kind without one never asks
/// (a slot, a contour: see `new_source`).
#[test]
fn each_kind_with_a_hole_list_asks() {
    for (kind, tool) in [(OpType::Drill, "DR-0600"), (OpType::Bore, "EM-0600-4FL"), (OpType::Thread, "")] {
        let st = away();
        let mut params = operation::seed_params(kind.ordinal());
        let found = operation::holes_of(&st.world, Some("Setup1"), &entity("A")).unwrap();
        match &mut params {
            OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => *holes = found,
            other => panic!("{other:?}"),
        }
        let tool = if tool.is_empty() {
            let (name, t) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "TM-0600-P125").expect("a thread mill");
            let add = camcraft_app::commands::AddTool::new(&st.world, name, t).unwrap();
            camcraft_app::commands::History::default().execute(&st.world, add);
            name
        } else {
            tool
        };
        let mut h = camcraft_app::commands::History::default();
        h.execute(&st.world, CreateOperation::new(&st.world, "Other", tool, entity("A"), params).unwrap());
        let notes = || model::operation_meta_of(&st.world, &model::find_by_name(&st.world, "Other").unwrap()).needs_review;
        assert!(notes().is_empty(), "{kind:?}");
        h.execute(&st.world, EditOperationLinks::new(&st.world, "Other", None, Some(entity("B"))).unwrap());
        assert_eq!(notes(), [ELSEWHERE], "{kind:?}");
    }
}

/// A file of an older version can have a list that is not on its Source, and no
/// note. It opens without a note, and posts what it posted. A note that is saved
/// comes back with the file.
#[test]
fn an_older_file_posts_as_before() {
    let mut st = away();
    let mut params = live(&st, "Cut").params;
    edit(OpType::Drill, &mut params);
    let made = CreateOperation::new(&st.world, "Old", "DR-0600", entity("B"), params).unwrap();
    st.execute_edit(made);
    st.run(CommandKind::DeleteByName("Cut".into()));
    let program = |st: &mut State| {
        st.generate_operation("Old");
        st.settle();
        camcraft_app::posting::post_setup_unwritten(&st.world).map(|p| p.program).map_err(|e| e.to_string())
    };
    let was = program(&mut st).unwrap();
    let text = project::save_text(&st.world).unwrap();
    assert!(!text.contains("needs_review"));
    let mut again = State::new();
    project::open(&again.world, &text).unwrap();
    assert_eq!(program(&mut again).unwrap(), was);

    let mut st = away();
    st.op_ui.set_src(&entity("B"));
    st.apply_operation_params("Cut");
    frames(&mut st, 1);
    let text = project::save_text(&st.world).unwrap();
    let mut again = State::new();
    project::open(&again.world, &text).unwrap();
    open(&mut again, "Cut");
    assert!(waits(&again));
    assert!(post(&mut again).starts_with("STOP Cut: "));
}
