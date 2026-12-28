//! The places of a page belong to the source that the page shows, all of them
//! together: two plates and a DXF profile that move one by one.
//! Gate map: covers ui::op_draft, ui::mcp_host.
//! Provenance: our own page law; the places are worked out by hand beside the
//! program, in whole millimetres.

use camcraft_app::commands::{AlignPartToSetup, Command, ImportDxf, ImportModel, MoveChainsToLayer, MoveModel, MoveSketch};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, OpType, SrcRef, Tilt};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;

use super::turn_doors::{ask, milled};
use super::{live, open};
use crate::state::{CommandKind, State};

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n-30\n20\n-15\n10\n30\n20\n-15\n10\n30\n20\n15\n10\n-30\n20\n15\n0\nENDSEC\n0\nEOF\n";
const SOURCES: [&str; 3] = ["Plate", "B", "P"];

fn src(name: &str) -> SrcRef {
    SrcRef::Entity(name.into())
}

/// A slot from X5 to X20 on `source`; two plates and a profile at the origin.
fn bench(source: &str) -> State {
    let mut st = milled(OpType::Slot);
    st.execute_edit(ImportModel::from_mesh("B", Mesh::from_facets(cube(Point3::new(-30.0, -15.0, -5.0), Point3::new(30.0, 15.0, 2.0)).facets.to_vec())));
    st.execute_edit(ImportDxf::from_bytes(&st.world, Some("Setup1"), "P.dxf", DXF.as_bytes(), &Default::default()).unwrap());
    let mut params = live(&st, "Cut").params;
    put(&mut params, [5.0, 0.0, 20.0, 0.0]);
    st.run(CommandKind::EditOperationParams { name: "Cut".into(), params });
    open(&mut st, "Cut");
    st.op_ui.set_src(&src(source));
    st.apply_operation_params("Cut");
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!((live(&st, "Cut").src, ends(&live(&st, "Cut").params)), (src(source), [5.0, 0.0, 20.0, 0.0]), "{}", *st.status);
    st.history.clear();
    st
}

fn put(params: &mut OpParams, to: [f64; 4]) {
    let OpParams::Slot { a, b, .. } = params else { panic!("a slot") };
    (*a, *b) = (Point2::new(to[0], to[1]), Point2::new(to[2], to[3]));
}

fn ends(params: &OpParams) -> [f64; 4] {
    let OpParams::Slot { a, b, .. } = params else { panic!("a slot") };
    [a.x, a.y, b.x, b.y]
}

fn near(got: [f64; 4], want: [f64; 4], what: &str) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6), "{what}: must be {want:?}, is {got:?}");
}

/// One command, with the first and the last step of the commands round it.
fn command(st: &mut State, c: impl Command + 'static) {
    st.page_before_commands();
    st.execute_edit(c);
    st.page_to_the_part();
}

fn place(st: &mut State, name: &str, (x, y): (f64, f64)) {
    if name == "P" {
        command(st, MoveSketch::new(&st.world, name, x, y, 0.0).unwrap());
    } else {
        let to = Location { pos: Point3::new(x, y, 0.0), ..Default::default() };
        command(st, MoveModel::new(&st.world, name, to).unwrap());
    }
}

/// The stored slot stays when its profile moves. The page has one new end: both
/// ends are of one slot, so both go along.
#[test]
fn both_ends_of_a_pending_slot_go_with_the_profile() {
    let mut st = bench("P");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    place(&mut st, "P", (10.0, 0.0));
    st.sync_ops_ui();
    near(ends(&st.op_ui.params), [15.0, 0.0, 35.0, 0.0], "page");
    st.apply_operation_params("Cut");
    st.drain_actions();
    near(ends(&live(&st, "Cut").params), [15.0, 0.0, 35.0, 0.0], "stored");
}

#[test]
fn a_page_follows_the_source_that_it_shows() {
    let mut st = bench("Plate");
    place(&mut st, "B", (10.0, 0.0));
    st.sync_ops_ui();
    st.op_ui.set_src(&src("B"));
    put(&mut st.op_ui.params, [5.0, 0.0, 15.0, 0.0]);
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    st.sync_ops_ui();
    near(ends(&st.op_ui.params), [-5.0, 0.0, 5.0, 0.0], "page");
    st.apply_operation_params("Cut");
    st.drain_actions();
    assert_eq!(live(&st, "Cut").src, src("B"));
    near(ends(&live(&st, "Cut").params), [-5.0, 0.0, 5.0, 0.0], "stored");
}

/// Each tool that is not on the list of the read-only ones waits, also one that
/// nobody knows; so a new mover cannot be missing.
#[test]
fn a_tool_that_can_change_the_document_waits_for_a_typed_number() {
    for (tool, waits) in [("face_to_size", true), ("import_model", true), ("repair_model", true), ("set_vise", true), ("a_tool_of_tomorrow", true), ("get_job", false), ("list_features", false)] {
        let mut st = bench("Plate");
        (st.op_page.typing, st.op_page.typing_here) = (true, true);
        let answer = ask(&mut st, tool, serde_json::json!({}));
        st.drain_actions();
        assert_eq!((answer.try_recv().is_err(), st.op_page.end_typing), (waits, waits), "{tool}");
    }
}

/// The page has no tilted plane when the end is typed, and Undo brings the
/// plane back: the number means another place there.
#[test]
fn a_plane_that_comes_back_takes_the_pending_places_back() {
    let mut st = milled(OpType::Slot);
    let mut params = live(&st, "Cut").params;
    *params.tilt_slot().unwrap() = Some(Tilt { a_deg: 0.0, b_deg: 0.0, origin: [10.0, 0.0, 0.0], basis_version: 1 });
    st.run(CommandKind::EditOperationParams { name: "Cut".into(), params: params.clone() });
    open(&mut st, "Cut");
    *st.op_ui.params.tilt_slot().unwrap() = None;
    st.apply_operation_params("Cut");
    st.drain_actions();
    st.sync_ops_ui();
    assert!(live(&st, "Cut").params.tilt().is_none(), "{}", *st.status);
    let OpParams::Slot { b, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a slot") };
    (*b, *plunge_feed) = (Point2::new(20.0, 6.0), 137.0);
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    assert!(st.status.contains("could not follow"), "{}", *st.status);
    st.sync_ops_ui();
    assert_eq!(st.op_ui.params.tilt(), params.tilt());
    near(ends(&st.op_ui.params), ends(&params), "page");
    let OpParams::Slot { plunge_feed, .. } = &st.op_ui.params else { panic!("a slot") };
    assert_eq!(*plunge_feed, 137.0, "a feed is no place");
}

/// An empty layer comes and goes: the outline is the same.
#[test]
fn a_layer_without_an_outline_changes_no_place() {
    let mut st = bench("P");
    let layer = MoveChainsToLayer::new(&st.world, "P", &[], "marks").unwrap();
    command(&mut st, layer);
    st.sync_ops_ui();
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    st.sync_ops_ui();
    assert!(!st.status.contains("could not follow"), "{}", *st.status);
    near(ends(&st.op_ui.params), [5.0, 0.0, 25.0, 0.0], "page");
}

/// An outline that goes to another layer is another outline for the program: the
/// places that were typed on it go back.
#[test]
fn another_outline_takes_the_pending_places_back() {
    let mut st = bench("P");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    let id = camcraft_app::sketch::find(&st.world, "P").unwrap().1.data.chains().closed[0].id;
    let layer = MoveChainsToLayer::new(&st.world, "P", &[id], "marks").unwrap();
    command(&mut st, layer);
    assert!(st.status.contains("could not follow"), "{}", *st.status);
    near(ends(&st.op_ui.params), [5.0, 0.0, 20.0, 0.0], "page");
}

/// The Source is one outline of a profile that has two, beside a profile with the
/// same layer. Only the outline that the Source reads counts.
#[test]
fn an_outline_that_the_source_does_not_read_changes_no_place() {
    let square = |y: i32| format!("0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n-30\n20\n{}\n10\n30\n20\n{}\n10\n30\n20\n{}\n10\n-30\n20\n{}\n", y - 15, y - 15, y + 15, y + 15);
    let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n", square(-20), square(20));
    for by_layer in [false, true] {
        let mut st = bench("P");
        for name in ["Q", "R"] {
            st.run(CommandKind::Select(None));
            let c = ImportDxf::from_bytes(&st.world, Some("Setup1"), &format!("{name}.dxf"), dxf.as_bytes(), &Default::default()).unwrap();
            st.execute_edit(c);
        }
        open(&mut st, "Cut");
        let chains = |st: &State, name: &str| camcraft_app::sketch::find(&st.world, name).unwrap().1.data.chains().closed.iter().map(|c| c.id).collect::<Vec<_>>();
        let (read, beside) = (chains(&st, "Q")[0], chains(&st, "Q")[1]);
        let feature = if by_layer { FeatureSel::SketchLayer("0".into()) } else { FeatureSel::SketchChain(read) };
        st.op_ui.set_src(&SrcRef::Selection(vec![GeoSel { entity: "Q".into(), feature }]));
        put(&mut st.op_ui.params, [5.0, -20.0, 25.0, -20.0]);
        st.page_to_the_part();
        // By outline: the other one of the same profile. By layer: the same
        // layer of the other profile.
        let (name, id) = if by_layer { ("R", chains(&st, "R")[0]) } else { ("Q", beside) };
        let other = MoveChainsToLayer::new(&st.world, name, &[id], "marks").unwrap();
        command(&mut st, other);
        assert!(!st.status.contains("could not follow"), "by layer {by_layer}: {}", *st.status);
        near(ends(&st.op_ui.params), [5.0, -20.0, 25.0, -20.0], "page");
        let own = MoveChainsToLayer::new(&st.world, "Q", &[read], "marks").unwrap();
        command(&mut st, own);
        assert!(st.status.contains("could not follow"), "by layer {by_layer}: {}", *st.status);
    }
}

/// The page says "1 edit" for one end, also after turns that leave a hair in the
/// numbers of the other one.
#[test]
fn a_turn_makes_no_second_edit() {
    let mut st = bench("Plate");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    let edits = st.page_edits().len();
    for deg in [30.0, 50.0, 7.0, 133.0] {
        st.run(CommandKind::TurnPart { setup: "Setup1".into(), angles: [0.0, 0.0, deg], pivot: TurnPivot::PartCentre });
        assert_eq!(st.page_edits().len(), edits, "{deg}");
        st.sync_ops_ui();
        assert_eq!(st.page_edits().len(), edits, "{deg}");
    }
    assert_eq!(edits, 1);
}

/// A window that is hidden lands an import with no frame round it. The next
/// frame takes the page along before it does anything else.
#[test]
fn a_door_outside_the_commands_is_caught_up() {
    let mut st = bench("Plate");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    st.execute_edit(AlignPartToSetup::turn_by(&st.world, "Setup1", [0.0, 0.0, 180.0], TurnPivot::WcsOrigin).unwrap());
    st.drain_actions();
    assert_eq!(st.op_page.late, 1, "the doors outside the commands are counted");
    near(ends(&st.op_ui.params), [-5.0, 0.0, -25.0, 0.0], "page");
}

#[derive(Clone, Copy, Debug)]
struct Doc {
    at: [(f64, f64); 3],
    src: usize,
    ends: [f64; 4],
}

fn moved(e: [f64; 4], (x, y): (f64, f64)) -> [f64; 4] {
    [e[0] + x, e[1] + y, e[2] + x, e[3] + y]
}

/// Random moves of the two plates and the profile, a source and ends that are
/// chosen and not applied, Apply, undo and redo.
#[test]
fn chains_of_sources_and_moves() {
    let mut pending_moves = [0; 3];
    for seed in 0..60_u32 {
        let mut x = 0x37a5_efe2 ^ seed.wrapping_mul(0x9e37_79b9);
        let mut roll = |n: usize| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as usize % n
        };
        let mut doc = Doc { at: [(0.0, 0.0); 3], src: roll(3), ends: [5.0, 0.0, 20.0, 0.0] };
        let mut st = bench(SOURCES[doc.src]);
        let (mut page_src, mut page_ends): (Option<usize>, Option<[f64; 4]>) = (None, None);
        let (mut done, mut undone): (Vec<Doc>, Vec<Doc>) = (Vec::new(), Vec::new());
        let (mut applied, mut said) = (false, Vec::new());
        for step in 0..16 {
            let before = doc;
            match roll(8) {
                0..=2 => {
                    let (n, to) = (roll(3), (roll(9) as f64 - 4.0, roll(9) as f64 - 4.0));
                    if to == doc.at[n] {
                        continue;
                    }
                    said.push(format!("{} to {to:?}", SOURCES[n]));
                    place(&mut st, SOURCES[n], to);
                    doc.at[n] = to;
                    if doc.src == n && n < 2 {
                        doc.ends = moved(doc.ends, (to.0 - before.at[n].0, to.1 - before.at[n].1));
                    }
                    done.push(before);
                    undone.clear();
                }
                3 => {
                    let n = roll(3);
                    said.push(format!("source {}", SOURCES[n]));
                    st.op_ui.set_src(&src(SOURCES[n]));
                    page_src = Some(n);
                }
                4 => {
                    // One end; both when an Undo can bring other ends back.
                    let shown = page_ends.unwrap_or(doc.ends);
                    let new = [if applied { shown[0] + 0.25 } else { shown[0] }, shown[1], shown[2] + 0.5 + f64::from(step), shown[3]];
                    said.push(format!("ends {new:?}"));
                    put(&mut st.op_ui.params, new);
                    page_ends = Some(new);
                }
                5 if page_src.is_some_and(|n| n != doc.src) || page_ends.is_some() => {
                    said.push("apply".into());
                    st.apply_operation_params("Cut");
                    st.drain_window_commands();
                    doc.src = page_src.take().unwrap_or(doc.src);
                    doc.ends = page_ends.take().unwrap_or(doc.ends);
                    applied = true;
                    done.push(before);
                    undone.clear();
                }
                6 if !done.is_empty() => {
                    said.push("undo".into());
                    st.run(CommandKind::Undo);
                    undone.push(doc);
                    doc = done.pop().unwrap();
                }
                7 if !undone.is_empty() => {
                    said.push("redo".into());
                    st.run(CommandKind::Redo);
                    done.push(doc);
                    doc = undone.pop().unwrap();
                }
                _ => continue,
            }
            // The page's own ends go with the source that the page showed.
            let shown = page_src.unwrap_or(before.src);
            if let Some(e) = &mut page_ends {
                let by = (doc.at[shown].0 - before.at[shown].0, doc.at[shown].1 - before.at[shown].1);
                *e = moved(*e, by);
                pending_moves[shown] += usize::from(by != (0.0, 0.0));
            }
            // What the document has now is no edit any more.
            page_src = page_src.filter(|n| *n != doc.src);
            st.sync_ops_ui();
            let what = format!("seed {seed}: {said:?}: {}", *st.status);
            assert_eq!(st.history.done_len(), done.len(), "{what}");
            let stored = live(&st, "Cut");
            assert_eq!((stored.src, st.op_ui.src()), (src(SOURCES[doc.src]), src(SOURCES[page_src.unwrap_or(doc.src)])), "{what}");
            near(ends(&stored.params), doc.ends, &format!("stored, {what}"));
            near(ends(&st.op_ui.params), page_ends.unwrap_or(doc.ends), &format!("page, {what}"));
        }
    }
    assert!(pending_moves.iter().all(|n| *n > 5), "each source moves under pending ends: {pending_moves:?}");
}
