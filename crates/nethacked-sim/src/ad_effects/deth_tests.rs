//! `cloak-mr-touch` replayed through C's `mhitm_ad_deth` (uhitm.c), the
//! hero branch: a Valkyrie in a cloak of magic resistance touched by Death.
//! Death's `mattacku`, `hitmu`'s dice and the knockback are other tests'; each touch
//! here takes C's `rn2(20)` from the trace and must say what C said.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId, MonsterSpeciesId, RoleId, WornMask};
use nethacked_types::{Attack, AttackType, Buc, Coord, DamageType, Locale, Tile};

use crate::oracle::{self, TraceEvent};
use crate::world::SimulationWorld;
use crate::GameEvent;

/// The trace's hero, wearing the cloak, with Death beside her.
fn world(t: &oracle::Trace) -> (SimulationWorld, ActorId) {
    let mut w = SimulationWorld::new_with_seed(7);
    w.locale = Locale::En;
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, crate::ALL_WORN);
    w.role_id = Some(RoleId::Valkyrie);
    oracle::hero_from_header(&mut w, t);
    let at = w.arena.actors[pid].coord;
    let east = Coord::new_unchecked(at.x + 1, at.y);
    w.level.set_tile(east, Tile::Room);
    let cloak = w
        .ruleset
        .create_item_record_by_id(
            ItemKindId::CLOAK_OF_MAGIC_RESISTANCE,
            ItemLocation::CarriedBy(pid),
            Buc::Uncursed,
        )
        .expect("cloak");
    let cloak = w.arena.spawn_item(cloak);
    w.setworn(Some(cloak), WornMask::W_ARMC);
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let death = create_monster_record(MonsterSpeciesId::DEATH, east, &mut rng);
    let death = w.arena.spawn_actor(death);
    (w, death)
}

/// Each touch: its `rn2(20)` and the two lines C printed around it.
fn touches(t: &oracle::Trace) -> Vec<(oracle::Draw, Vec<String>)> {
    let mut out: Vec<(oracle::Draw, Vec<String>)> = Vec::new();
    let mut reach = None;
    for e in &t.events {
        match e {
            TraceEvent::Msg(m) if m.ends_with(" reaches out with its deadly touch.") => {
                reach = Some(m.clone());
            }
            TraceEvent::Rng(d) if d.site.starts_with("mhitm_ad_deth ") => {
                out.push((d.clone(), vec![reach.take().expect("reach-out line")]));
            }
            TraceEvent::Msg(m) => {
                if let Some((_, lines)) = out.last_mut().filter(|(_, l)| l.len() == 1) {
                    lines.push(m.clone());
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn cloak_mr_touch_replays_mhitm_ad_deth() {
    let t = oracle::load("cloak-mr-touch");
    let (mut w, death) = world(&t);
    assert!(w.antimagic(), "the cloak's EAntimagic");
    let attack = Attack {
        at: AttackType::Touch,
        ad: DamageType::Death,
        n: 8,
        d: 8,
    };
    let all = touches(&t);
    assert!(all.len() > 20, "{} touches", all.len());
    assert!(
        all.iter().any(|(d, _)| d.result >= 17),
        "a roll that kills without MR"
    );
    for (draw, want) in all {
        let roll = draw.result;
        w.attach_tape(vec![draw]);
        let mut events = Vec::new();
        let mut mhm = crate::mhitm_ad::MhitmData {
            damage: 30,
            ..Default::default()
        };
        let hero = w.player_id;
        w.mhitm_adtyping(death, &attack, hero, &mut mhm, &mut events);
        assert_eq!(w.tape_left(), 0, "rn2(20)={roll}");
        let got: Vec<String> = events
            .iter()
            .filter_map(|e| match e {
                GameEvent::LogMessage { text } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(got, want, "rn2(20)={roll}");
        assert_eq!(
            mhm.damage,
            if roll < 5 { 0 } else { 30 },
            "rn2(20)={roll}"
        );
    }
}
