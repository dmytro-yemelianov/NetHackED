//! The dev-only `stage` text action: one deterministic step to a game state.
use nethacked_agent::commands::ActionArgs;
use nethacked_agent::screen::CellKind;
use nethacked_agent::{AgentSession, Answer, Command, Reply};
use serde_json::{json, Value};

fn dev() -> AgentSession {
    let mut s = AgentSession::new(7).unwrap();
    s.set_dev(true);
    s
}

fn stage(s: &mut AgentSession, v: Value) {
    s.stage(&v.to_string()).unwrap();
}

fn carried(s: &AgentSession) -> Vec<(String, u32)> {
    let w = s.world();
    w.arena
        .items_carried_by(w.player_id)
        .into_iter()
        .map(|id| (w.arena.items[id].name.clone(), w.arena.items[id].quantity))
        .collect()
}

fn conditions(s: &AgentSession) -> Vec<String> {
    s.status().conditions
}

#[test]
fn three_daggers_are_one_stack_and_t_throws_two() {
    let mut s = dev();
    let before = carried(&s).len();
    stage(
        &mut s,
        json!({"items":[{"name":"dagger","qty":3,"buc":"uncursed","spe":0,"worn":"quiver"}]}),
    );
    let c = carried(&s);
    assert_eq!(c.len(), before + 1);
    assert_eq!(c.last().unwrap(), &("dagger".to_string(), 3));
    let staged = s.world().arena.items_carried_by(s.world().player_id)[before];
    assert_eq!(s.world().uquiver(), Some(staged));
    // `2t`: the count caps the volley (C ok_to_throw's shotlimit); the world
    // is the one the engine reaches by the same throw on a twin.
    let mut twin = s.world().clone();
    let item = before;
    twin.step_player_action(nethacked_sim::ActionAst::Throw {
        item,
        count: None,
        shotlimit: Some(2),
        dir: Some(nethacked_types::Direction::East),
    });
    let letter = nethacked_agent::inventory_letter(item);
    s.command(Command::Count(2), &[]);
    let r = s.command(
        Command::Throw,
        &[
            Answer::Item(letter),
            Answer::Direction(nethacked_types::Direction::East),
        ],
    );
    assert!(matches!(r, Reply::Done { .. }), "{r:?}");
    assert_eq!(
        serde_json::to_value(s.world()).unwrap(),
        serde_json::to_value(&twin).unwrap()
    );
    let left = carried(&s)
        .into_iter()
        .find(|(n, q)| n == "dagger" && *q <= 2);
    let left = left.map_or(3, |x| x.1);
    assert_eq!(3 - left, 2, "threw {} of 3", 3 - left);
}

#[test]
fn staged_gold_is_the_purses() {
    let mut s = dev();
    let (before, purse) = (carried(&s), s.world().player_gold);
    stage(&mut s, json!({"items":[{"name":"gold piece","qty":30}]}));
    assert_eq!((carried(&s), s.world().player_gold), (before, purse + 30));
    let rows = s.inventory_rows();
    let text = format!("{} gold pieces", purse + 30);
    let row = rows.iter().find(|r| r.text == text).unwrap();
    assert_eq!((row.index, row.letter.as_deref()), (None, Some("$")));
    assert_eq!(
        (row.glyph.as_deref(), rows[0].text.as_str()),
        (Some("$"), "Coins")
    );
}

#[test]
fn strangled_and_flying_show_in_the_status() {
    let mut s = dev();
    assert!(!conditions(&s).iter().any(|c| c == "Strngl" || c == "Fly"));
    stage(
        &mut s,
        json!({"intrinsics":[{"prop":"Strangled"},{"prop":"Flying"}]}),
    );
    let c = conditions(&s);
    assert!(c.contains(&"Strngl".to_string()), "{c:?}");
    assert!(c.contains(&"Fly".to_string()), "{c:?}");
}

/// A passable spot the hero cannot see, within warning range.
fn hidden_spot(s: &AgentSession) -> (i32, i32) {
    let w = s.world();
    let here = s.player_coord().unwrap();
    let (seen, _) = w.compute_perception();
    for y in 0..nethacked_sim::ROWNO {
        for x in 0..nethacked_sim::COLNO {
            let c = nethacked_sim::Coord::new_unchecked(x, y);
            let (dx, dy) = (x as i32 - here.x as i32, y as i32 - here.y as i32);
            if w.level.is_passable(c) && !seen.contains(&c) && dx * dx + dy * dy < 100 {
                return (dx, dy);
            }
        }
    }
    panic!("no hidden spot on this level");
}

#[test]
fn warning_shows_a_digit_for_a_hostile_out_of_sight() {
    let mut s = dev();
    let (dx, dy) = hidden_spot(&s);
    stage(
        &mut s,
        json!({"intrinsics":[{"prop":"Warning"}],
               "monsters":[{"name":"minotaur","dx":dx,"dy":dy,"peaceful":false}]}),
    );
    let warn: Vec<_> = s
        .screen()
        .rows
        .iter()
        .flatten()
        .filter(|c| c.kind == CellKind::Warning)
        .copied()
        .collect();
    assert_eq!(warn.len(), 1, "one warning cell");
    assert!(warn[0].ch.is_ascii_digit());
}

#[test]
fn invisible_hero_without_see_invisible_is_hidden() {
    let mut s = dev();
    let hero = |s: &AgentSession| {
        s.screen()
            .rows
            .iter()
            .flatten()
            .filter(|c| c.kind == CellKind::Hero)
            .count()
    };
    assert_eq!(hero(&s), 1);
    stage(&mut s, json!({"intrinsics":[{"prop":"Invis"}]}));
    assert_eq!(hero(&s), 0, "the engine hides the hero cell (canspotself)");
    stage(&mut s, json!({"intrinsics":[{"prop":"See_invisible"}]}));
    assert_eq!(hero(&s), 1);
}

#[test]
fn skills_with_slots_raise_the_enhance_menu() {
    let mut s = dev();
    stage(&mut s, json!({"skills":{"dagger":"Basic","slots":3}}));
    match s.command(Command::Enhance, &[]) {
        Reply::Ask(p) => assert_eq!(p.id, "select_menu:enhance"),
        other => panic!("expected the menu, got {other:?}"),
    }
}

#[test]
fn worn_armor_and_rings_recompute_ac() {
    let mut s = dev();
    let ac = s.status().ac;
    stage(
        &mut s,
        json!({"items":[{"name":"plate mail","worn":"armor"}]}),
    );
    assert!(s.status().ac < ac);
    stage(
        &mut s,
        json!({"items":[{"name":"ring of levitation","worn":"ring_left"}]}),
    );
    assert!(conditions(&s).contains(&"Lev".to_string()));
}

#[test]
fn hp_and_level() {
    let mut s = dev();
    stage(&mut s, json!({"hp": 3, "level": 5}));
    let st = s.status();
    assert_eq!((st.hp, st.xl), (3, 5));
}

#[test]
fn refused_without_dev_mode_and_on_bad_input() {
    let mut s = AgentSession::new(7).unwrap();
    let before = serde_json::to_value(s.world()).unwrap();
    let e = s.stage("{}").unwrap_err();
    assert!(e.contains("dev mode"), "{e}");
    let args = ActionArgs {
        text: Some("{}".into()),
        ..Default::default()
    };
    assert!(s.step_named("stage", &args).is_err());
    assert_eq!(serde_json::to_value(s.world()).unwrap(), before);

    let mut d = dev();
    let before = serde_json::to_value(d.world()).unwrap();
    for bad in [
        r#"{"items":[{"name":"dagger"},{"name":"no such thing"}]}"#,
        r#"{"intrinsics":[{"prop":"Nope"}]}"#,
        r#"{"monsters":[{"name":"jackal","dx":-500,"dy":0}]}"#,
        r#"{"skills":{"dagger":"Godlike"}}"#,
        r#"{"unknown":1}"#,
        "not json",
    ] {
        assert!(d.stage(bad).is_err(), "{bad}");
    }
    assert_eq!(
        serde_json::to_value(d.world()).unwrap(),
        before,
        "nothing half-applied"
    );
}

#[test]
fn two_sessions_staged_alike_show_the_same_screen() {
    let spec = json!({
        "items":[{"name":"dagger","qty":3,"worn":"quiver"}],
        "intrinsics":[{"prop":"Warning"},{"prop":"Flying"}],
        "skills":{"dagger":"Basic","slots":3},
        "hp": 9, "level": 2
    });
    let (mut a, mut b) = (dev(), dev());
    stage(&mut a, spec.clone());
    stage(&mut b, spec);
    assert_eq!(a.screen(), b.screen());
    assert_eq!(a.status(), b.status());
}

#[test]
fn jsonrpc_style_text_action_accepts_an_object() {
    let a = nethacked_agent::commands::action_args_from_json(
        &json!({"action":"stage","stage":{"hp":4}}),
        None,
    )
    .unwrap();
    let mut s = dev();
    s.step_named("stage", &a).unwrap();
    assert_eq!(s.status().hp, 4);
}
