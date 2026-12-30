//! Local probe of #10170, never published: the pairs that the planned check finds in each document that posts.
use flecs_ecs::prelude::World;
use std::io::Write;

use crate::fixture::{FixtureBox, MeshedFixture};
use crate::fixture_clash::{PENETRATION_MM, Solid};
use crate::{active_program, fixture, model, setup, setup_stock, stock_sim};

pub fn count(world: &World) {
    let Ok(out) = std::env::var("CAM_PROBE_OUT") else { return };
    let who = std::env::var("CAM_PROBE_NAME").ok().unwrap_or_else(|| std::thread::current().name().unwrap_or("?").to_owned());
    let mut lines = Vec::new();
    let fixtures: Vec<_> = model::named_entities(world).into_iter().filter(|(_, e)| model::is_fixture(world, e) && model::is_model(world, e)).collect();
    let ops = active_program::active(world);
    let mut setups: Vec<Option<String>> = Vec::new();
    for (_, e) in &ops {
        let Some(op) = model::operation_of(world, e) else { continue };
        let s = setup::effective(world, op.setup.as_deref());
        if !setups.contains(&s) {
            setups.push(s);
        }
    }
    let (mut in_stock, mut struck, mut asked) = (0, 0, 0);
    for s in &setups {
        let Some(stock) = setup_stock::effective_stock_facets(world, s.as_deref()) else { continue };
        let block = Solid::new(&stock);
        for (f, e) in &fixtures {
            let def = fixture::def_of(world, e);
            let of = setup::effective(world, def.as_ref().and_then(|d| d.setup.as_deref()));
            if of == *s {
                continue;
            }
            let ours = def.as_ref().is_some_and(|d| d.vise.is_some() || d.plate.plate.is_some());
            let Some(tris) = model::world_facets(world, e) else { continue };
            let tris: Vec<_> = tris.to_vec();
            let steel = Solid::new(&tris);
            if block.clash(&steel, PENETRATION_MM).is_none() && !block.unread(&steel, PENETRATION_MM) {
                continue;
            }
            let Some(b) = model::entity_world_aabb(world, e) else { continue };
            let mk = || FixtureBox { min: b.min, max: b.max };
            let (boxes, meshes) = ([mk()], [MeshedFixture::new(f.clone(), mk(), tris.clone().into())]);
            let mut hit = Vec::new();
            for (n, oe) in &ops {
                let Some(op) = model::operation_of(world, oe).filter(|op| setup::effective(world, op.setup.as_deref()) == *s) else { continue };
                let Some(cache) = model::toolpath_of(world, oe) else { continue };
                let joints = crate::pole_swing::mounted(world, op.setup.as_deref());
                match crate::fixture_struck::op_hits_by(world, Some(oe), &op, &cache.path, (&boxes, &[]), &meshes, joints) {
                    Ok(h) if h.is_empty() => {}
                    Ok(_) => hit.push(n.clone()),
                    Err(_) => hit.push(format!("{n}?")),
                }
            }
            in_stock += 1;
            struck += usize::from(!hit.is_empty());
            asked += usize::from(!hit.is_empty() && !ours);
            let same_hold = matches!(stock_sim::carry::entry(world, s.as_deref(), of.as_deref()), Ok(stock_sim::carry::Entry::Clip));
            lines.push(format!("PAIR\t{who}\t{s:?}\t{f}\t{of:?}\tours={ours}\tclip={same_hold}\thit={hit:?}"));
        }
    }
    lines.push(format!("DOC\t{who}\tsetups={}\tfixtures={}\tin_stock={in_stock}\tstruck={struck}\tasked={asked}", setups.len(), fixtures.len()));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(out) {
        let _ = f.write_all((lines.join("\n") + "\n").as_bytes());
    }
}
