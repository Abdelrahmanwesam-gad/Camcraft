//! #9760: a ribbon group with no menu (Setup) shows no arrow beside its name, its name is no
//! button, and a click on it opens nothing. A group with a menu keeps both. The folded
//! ribbon says the same.
//! Gate map: covers ui::egui_app::panes (ribbon_row, ribbon_fold).
//! Provenance: our own tests over our own ribbon; no vendor material.

use egui::{Pos2, Rect, Shape, Vec2};

use super::super::ribbon_kit_row::drawn;
use super::*;

/// Every painted shape of the last frame, flattened, in paint order.
fn shapes(h: &H) -> Vec<Shape> {
    fn walk(s: &Shape, out: &mut Vec<Shape>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            s => out.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// Where the kit puts the arrow of a group label: a little right of the end of its word.
fn arrow_zone(h: &H, label: Rect, word: &str) -> Rect {
    let kt = solidcraft_theme::Tokens::get();
    let painter = h.ctx.layer_painter(egui::LayerId::background());
    let w = painter.layout_no_wrap(word.to_owned(), egui::FontId::proportional(kt.font_caption), kt.text_dim).size().x;
    Rect::from_center_size(Pos2::new(label.center().x + w / 2.0 + 1.0, label.center().y + 0.5), Vec2::splat(3.0))
}

/// Whether the last shape that is no text and touches `zone` is a fill of the card's colour (a
/// cover) and not the arrow of the kit.
fn covered(h: &H, zone: Rect) -> bool {
    let ink = theme::current().ink;
    let last = shapes(h).into_iter().filter(|s| !matches!(s, Shape::Text(_))).filter(|s| s.visual_bounding_rect().intersects(zone)).next_back();
    matches!(last, Some(Shape::Rect(r)) if r.fill == ink)
}

#[test]
fn a_group_with_no_menu_has_no_arrow_and_no_button_and_opens_nothing() {
    let mut h = shell();
    let row = drawn(&h);
    let (mut none, mut some) = (0, 0);
    for g in row.groups.iter().filter(|g| g.label.is_some()) {
        let label = g.label.expect("a label");
        let cover = covered(&h, arrow_zone(&h, label, g.title));
        let button = h.query_by_role_and_label(Role::Button, &panes::group_name(g.title)).is_some();
        if g.cmds.is_empty() {
            none += 1;
            assert!(cover, "{}: the arrow of the kit is covered", g.title);
            assert!(!button, "{}: the name of a group with no menu is no button", g.title);
        } else {
            some += 1;
            assert!(!cover, "{}: a group with a menu keeps its arrow", g.title);
            assert!(button, "{}: a group with a menu has its button", g.title);
        }
    }
    assert!(none >= 1 && some >= 2, "the row has groups of both kinds: {none} without, {some} with a menu");
    // A click on the name of Setup: no menu opens, no setup is made.
    let setup = row.groups.iter().find(|g| g.title == "Setup").and_then(|g| g.label).expect("the Setup label");
    let setups = camcraft_app::setup::names(&h.state().state.world);
    super::click_viewport(&mut h, setup.center());
    h.run_steps(3);
    let rows = h.ctx.data(|d| d.get_temp::<Vec<(panes::Cmd, Rect)>>(egui::Id::unique(panes::DROP_KEY)));
    assert!(rows.is_none(), "a click on the name opens no menu: {rows:?}");
    assert!(!panes::ribbon_row::any_fixed_open(&h.ctx), "no group menu is open");
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), setups, "the name is no Setup button");
}

#[test]
fn the_folded_ribbon_shows_a_group_with_no_menu_as_a_word() {
    let mut h = shell();
    pick(&mut h, panes::RIBBON);
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Button, &panes::group_name("Setup")).is_none(), "Setup is no button");
    assert!(h.query_by_role_and_label(Role::Button, &panes::group_name("2D")).is_some(), "2D is a button");
    let texts = super::super::structural::painted(&h);
    assert!(texts.iter().any(|(t, _)| t == "Setup"), "the word Setup is painted");
}
