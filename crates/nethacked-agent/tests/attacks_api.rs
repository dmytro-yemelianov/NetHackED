//! A1: the attacks in the API. `stage` places a monster with its pack, the
//! hero held, engulfed, stoning, slimed or sick, the Wizard and a long worm
//! with its tail; the screen draws the engulfed hero, the tail and the path
//! of a ray. C: display.c swallowed, newsym, tmp_at; mhitu.c gulpmu.

use nethacked_agent::effects::ScreenEffect;
use nethacked_agent::screen::CellKind;
use nethacked_agent::AgentSession;
use nethacked_sim::ActionAst;
use serde_json::{json, Value};

#[path = "support/made.rs"]
mod support_made;

fn dev() -> AgentSession {
    support_made::dev_on_open_floor(15)
}

fn stage(s: &mut AgentSession, v: Value) -> Result<(), String> {
    s.stage(&v.to_string()).map(|_| ())
}

#[test]
fn a_staged_monster_carries_what_it_is_given() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"water nymph","dx":2,"dy":0,
            "carries":[{"name":"mirror"},{"name":"dagger","qty":3,"buc":"cursed"}]}]}),
    )
    .unwrap();
    let w = s.world();
    let (id, _) = w
        .arena
        .actors
        .iter()
        .find(|(_, a)| a.name.contains("nymph"))
        .unwrap();
    let mut pack: Vec<_> = w
        .arena
        .items_carried_by(id)
        .into_iter()
        .map(|i| (w.arena.items[i].name.clone(), w.arena.items[i].quantity))
        .collect();
    pack.sort(); // the arena gives them by their slots
    assert_eq!(pack, [("dagger".into(), 3), ("mirror".into(), 1)]);
    assert!(stage(
        &mut s,
        json!({"monsters":[{"name":"newt","carries":[{"name":"nosuch"}]}]})
    )
    .is_err());
}

#[test]
fn the_wizard_can_be_staged() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"Wizard of Yendor","dx":3,"dy":0}]}),
    )
    .unwrap();
    assert!(s
        .world()
        .arena
        .actors
        .values()
        .any(|a| a.name.contains("Wizard")));
}

#[test]
fn a_held_hero_has_her_holder_and_is_not_inside() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"owlbear","dx":1,"dy":0}],"hero":{"held_by":0}}),
    )
    .unwrap();
    let w = s.world();
    assert!(w.plight.ustuck.is_some() && !w.plight.uswallow);
    // a monster that is not next to her cannot hold her
    let far = json!({"monsters":[{"name":"owlbear","dx":3,"dy":0}],"hero":{"held_by":0}});
    assert!(stage(&mut s, far).is_err());
}

#[test]
fn an_engulfed_hero_sees_only_the_stomach() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"fog cloud","dx":2,"dy":0}],
               "hero":{"engulfed_by":0,"swallow_turns":4}}),
    )
    .unwrap();
    let w = s.world();
    let at = w.hero_coord();
    assert!(w.plight.uswallow && w.plight.uswldtim == 4);
    let rows = s.screen().rows;
    let shown: Vec<(usize, usize)> = (0..rows.len())
        .flat_map(|y| (0..rows[y].len()).map(move |x| (x, y)))
        .filter(|&(x, y)| rows[y][x].kind != CellKind::Blank)
        .collect();
    assert_eq!(shown.len(), 9, "{shown:?}");
    assert!(shown
        .iter()
        .all(|&(x, y)| x.abs_diff(at.x) <= 1 && y.abs_diff(at.y) <= 1));
    assert_eq!(rows[at.y][at.x].kind, CellKind::Hero);
    let corner = rows[at.y - 1][at.x - 1];
    assert_eq!((corner.kind, corner.ch), (CellKind::Swallow, '/'));
    assert_eq!(rows[at.y][at.x + 1].ch, '|');
    // the observation's map is the same screen
    assert_eq!(s.get_observation().ascii_map.matches('/').count(), 2);
}

#[test]
fn a_long_worm_shows_its_tail() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"long worm","dx":2,"dy":0,"tail":[[3,0],[4,0]]}]}),
    )
    .unwrap();
    let at = s.world().hero_coord();
    let rows = s.screen().rows;
    assert_eq!(rows[at.y][at.x + 2].ch, 'w');
    for dx in [3, 4] {
        let c = rows[at.y][at.x + dx];
        assert_eq!((c.ch, c.kind), ('~', CellKind::Monster), "tail at +{dx}");
    }
    // a tail that is not joined to its head is refused
    let apart = json!({"monsters":[{"name":"long worm","dx":2,"dy":0,"tail":[[5,0]]}]});
    assert!(stage(&mut s, apart).is_err());
    let not_a_worm = json!({"monsters":[{"name":"newt","dx":2,"dy":0,"tail":[[3,0]]}]});
    assert!(stage(&mut s, not_a_worm).is_err());
}

#[test]
fn stoning_sliming_and_sickness_are_staged_through_the_engine() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"hero":{"stoning":5,"slimed":9,"sick":{"turns":20,"kind":"food"}}}),
    )
    .unwrap();
    let w = s.world();
    assert_eq!((w.stoned_left(), w.slimed_left()), (5, 9));
    assert_eq!(w.plight.usick_type, 1);
    let c = s.status().conditions;
    assert!(
        c.contains(&"Stone".into()) && c.contains(&"Slime".into()),
        "{c:?}"
    );
    assert!(c.contains(&"FoodPois".into()), "{c:?}");
    // held by a sea monster is C's `Grab`, by anything else no default condition
    let mut eel = dev();
    stage(
        &mut eel,
        json!({"monsters":[{"name":"giant eel","dx":1,"dy":0}],"hero":{"held_by":0}}),
    )
    .unwrap();
    assert_eq!(eel.status().conditions, ["Grab"]);
    let mut owl = dev();
    stage(
        &mut owl,
        json!({"monsters":[{"name":"owlbear","dx":1,"dy":0}],"hero":{"held_by":0}}),
    )
    .unwrap();
    assert!(owl.status().conditions.is_empty());
}

#[test]
fn a_breath_is_an_effect_with_c_symbols_and_colours() {
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"red dragon","dx":4,"dy":0}],"hp":500}),
    )
    .unwrap();
    let mut rays = Vec::new();
    for _ in 0..60 {
        s.step_menu_requested(ActionAst::Wait).unwrap();
        rays = s.effects();
        if !rays.is_empty() {
            break;
        }
    }
    let Some(ScreenEffect::Ray { squares }) = rays.first() else {
        panic!("the dragon breathed: {rays:?}");
    };
    assert!(!squares.is_empty());
    // a horizontal fire ray: C's S_hbeam in zapcolors[fire]
    assert!(squares
        .iter()
        .all(|(_, c)| c.kind == CellKind::Zap && c.color == 9));
    assert!(squares.iter().any(|(_, c)| c.ch == '-'));
}

// C: explode.c:388-438 explode's tmp_at, mon_explodes (adtyp_to_expltype:
// a gas spore's AD_PHYS is EXPL_NOXIOUS); display.c explodecolors[]
#[test]
fn a_gas_spore_blast_is_an_effect_drawn_once() {
    use nethacked_data::symbols::{cmap, MAP_SYMS};
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"gas spore","dx":1,"dy":0}],"hp":500}),
    )
    .unwrap();
    let spore = s.player_coord().unwrap();
    let spore = nethacked_sim::Coord::new_unchecked(spore.x + 1, spore.y);
    let mut fx = Vec::new();
    for _ in 0..60 {
        s.step(ActionAst::MeleeAttack(spore)).unwrap();
        fx = s.effects();
        if !fx.is_empty() {
            break;
        }
    }
    let Some(ScreenEffect::Explosion { squares }) = fx.first() else {
        panic!("the spore burst: {fx:?}");
    };
    assert_eq!(squares.len(), 9);
    assert!(squares
        .iter()
        .all(|(_, c)| c.kind == CellKind::Zap && c.color == 2));
    let mc = MAP_SYMS[cmap::S_expl_mc].symbol;
    assert_eq!(squares[4], (spore, squares[4].1));
    assert_eq!(squares[4].1.ch, mc);
    assert_eq!(fx[0].squares(), &squares[..]);
    // F185: a redraw without a step draws none (tmp_at, DISP_END)
    assert!(s.effects().is_empty());
}

// C: do.c cmd_safety_prevention, donull; detect.c dosearch (F189)
#[test]
fn a_search_or_rest_next_to_a_hostile_is_refused_unless_forced() {
    use nethacked_agent::{Command, Reply};
    let mut s = dev();
    stage(
        &mut s,
        json!({"monsters":[{"name":"jackal","dx":1,"dy":0}],"hp":500}),
    )
    .unwrap();
    let turn = s.world().scheduler.turn;
    let Reply::Done { messages, .. } = s.command(Command::Search, &[]) else {
        panic!("search");
    };
    assert_eq!(
        messages,
        ["You already found a monster.  Use 'm' prefix to force another search."]
    );
    // a Norep: the same refusal again says nothing
    let Reply::Done { messages, .. } = s.command(Command::Search, &[]) else {
        panic!("search");
    };
    assert!(messages.is_empty(), "{messages:?}");
    let Reply::Done { messages, .. } = s.command(Command::Wait, &[]) else {
        panic!("wait");
    };
    assert_eq!(
        messages,
        ["Are you waiting to get hit?  Use 'm' prefix to force a no-op (to rest)."]
    );
    assert_eq!(s.world().scheduler.turn, turn);
    // `m s`: forced, the search takes its turn
    s.step_menu_requested(ActionAst::Search).unwrap();
    assert!(s.world().scheduler.turn > turn || s.world().game_end().is_some());
}
