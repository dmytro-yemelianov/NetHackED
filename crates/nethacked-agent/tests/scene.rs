use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_arena::{ActorRecord, ActorSex, ActorSpecies};
use nethacked_core::Direction;
use nethacked_scene::{check_pair, Effect, Feature, Pos, Sense, Terrain, Theme, Trap};
use nethacked_sim::{ActionAst, GameEvent};
use nethacked_types::{
    Alignment, BranchId, Coord, DoorState, Intrinsics, Tile, TrapRecord, TrapType,
};

#[test]
fn fresh_session_produces_valid_scene() {
    let session = AgentSession::new(42).unwrap();
    let mut tracker = SceneTracker::new();
    let scene = tracker.translate_session(&session, &["Welcome.".into()], &["Dlvl:1".into()]);

    assert_eq!(scene.check(), Ok(()));
    assert_eq!(scene.seq, 1);
    assert_eq!(scene.level.width, 80);
    assert_eq!(scene.level.height, 21);
    assert_eq!(scene.level.theme, Theme::Main);
    assert_eq!(scene.cells.len(), 80 * 21);

    let hero_cell = scene.cell(scene.hero.at).expect("hero cell exists");
    assert!(hero_cell.terrain.is_some());
    assert!(hero_cell.seen);

    assert!(
        scene.cells.iter().any(|c| c.terrain.is_none()
            && !c.seen
            && !c.lit
            && c.feature.is_none()
            && !c.engraving),
        "unknown ground should stay blank"
    );
    assert_eq!(scene.hud.messages, vec!["Welcome."]);
    assert_eq!(scene.hud.status, vec!["Dlvl:1"]);
    assert!(scene.hud.vitals.is_some());
}

#[test]
fn two_turns_satisfy_check_pair_and_json_round_trip() {
    let mut session = AgentSession::new(42).unwrap();
    let mut tracker = SceneTracker::new();

    let s1 = tracker.translate_session(&session, &[], &[]);
    session.step(ActionAst::Wait).unwrap();
    let s2 = tracker.translate_session(&session, &[], &[]);

    assert_eq!(s1.check(), Ok(()));
    assert_eq!(s2.check(), Ok(()));
    assert_eq!(check_pair(&s1, &s2), Ok(()));
    assert!(s2.seq > s1.seq);
    assert!(s2.turn >= s1.turn);

    let json = serde_json::to_string(&s2).expect("serialize scene");
    let decoded: nethacked_scene::Scene = serde_json::from_str(&json).expect("deserialize scene");
    assert_eq!(decoded, s2);
    assert_eq!(decoded.check(), Ok(()));
}

fn spawn_jackal(session: &mut AgentSession, coord: Coord) -> nethacked_arena::ActorId {
    let actor = ActorRecord {
        sex: Some(ActorSex::Male),
        species: Some(ActorSpecies::Vanilla("JACKAL".into())),
        name: "jackal".into(),
        coord,
        hp: 5,
        max_hp: 5,
        ac: 7,
        level: 0,
        speed: 12,
        movement: 0,
        alignment: Alignment::Unaligned,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_unique: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };
    session.world_mut().arena.actors.insert(actor)
}

#[test]
fn track_id_is_kept_while_known_and_never_reused_after_loss() {
    let mut session = AgentSession::new(42).unwrap();
    let hero = session.world().hero_coord();
    let near = Coord::new(hero.x + 1, hero.y).unwrap();
    let hidden_pos = Coord::new(1, 1).unwrap();

    // Ensure the adjacent tile is open room floor and visible, and (1, 1) is solid stone.
    session.world_mut().level.set_tile(near, Tile::Room);
    session.world_mut().level.set_tile(hidden_pos, Tile::Stone);
    // The pet may have started there.
    let there = |s: &AgentSession| {
        let mut on = s.world().arena.actors.iter();
        on.find(|(_, m)| m.coord == near).map(|(id, _)| id)
    };
    while let Some(other) = there(&session) {
        session.world_mut().arena.actors.remove(other);
    }
    let id = spawn_jackal(&mut session, near);

    let mut tracker = SceneTracker::new();
    let s1 = tracker.translate_session(&session, &[], &[]);
    assert_eq!(s1.check(), Ok(()));
    let c1 = s1
        .creature_at(Pos::new(near.x as u16, near.y as u16))
        .expect("jackal seen");
    assert_eq!(c1.sense, Sense::Seen);
    let t1 = c1.track.expect("track assigned");

    // Still known on the next frame -> same track.
    let s2 = tracker.translate_session(&session, &[], &[]);
    let c2 = s2
        .creature_at(Pos::new(near.x as u16, near.y as u16))
        .expect("jackal still seen");
    assert_eq!(c2.track, Some(t1));

    // Move out of sight -> lost from scene.
    session.world_mut().arena.actors[id].coord = hidden_pos;
    let s3 = tracker.translate_session(&session, &[], &[]);
    assert_eq!(s3.check(), Ok(()));
    assert!(s3
        .creature_at(Pos::new(near.x as u16, near.y as u16))
        .is_none());
    assert!(s3
        .creature_at(Pos::new(hidden_pos.x as u16, hidden_pos.y as u16))
        .is_none());

    // Returns to sight -> must NOT regain the old track.
    session.world_mut().arena.actors[id].coord = near;
    let s4 = tracker.translate_session(&session, &[], &[]);
    assert_eq!(s4.check(), Ok(()));
    let c4 = s4
        .creature_at(Pos::new(near.x as u16, near.y as u16))
        .expect("jackal seen again");
    let t4 = c4.track.expect("new track assigned");
    assert_ne!(t4, t1, "lost creature must never regain its old track");
}

#[test]
fn a_square_two_share_shows_the_same_one_every_frame() {
    let mut session = AgentSession::new(42).unwrap();
    let hero = session.world().hero_coord();
    let near = Coord::new(hero.x + 1, hero.y).unwrap();
    session.world_mut().level.set_tile(near, Tile::Room);
    spawn_jackal(&mut session, near);
    spawn_jackal(&mut session, near);
    let mut tracker = SceneTracker::new();
    let first = tracker.translate_session(&session, &[], &[]).creatures;
    assert!(!first.is_empty());
    for _ in 0..32 {
        let next = tracker.translate_session(&session, &[], &[]).creatures;
        assert_eq!(next, first);
    }
}

#[test]
fn all_tiles_and_traps_map_without_panicking() {
    let mut session = AgentSession::new(42).unwrap();
    let tiles = [
        Tile::Stone,
        Tile::Wall { horizontal: true },
        Tile::Wall { horizontal: false },
        Tile::Corr,
        Tile::Room,
        Tile::Door {
            state: DoorState::Open,
            trapped: false,
        },
        Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        },
        Tile::Door {
            state: DoorState::Locked,
            trapped: true,
        },
        Tile::Door {
            state: DoorState::Broken,
            trapped: false,
        },
        Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        },
        Tile::SecretDoor {
            locked: false,
            trapped: false,
        },
        Tile::Stairs { up: true },
        Tile::Stairs { up: false },
        Tile::BranchStairs {
            branch: BranchId::GnomishMines,
            level: 1,
            up: false,
        },
        Tile::Room,
        Tile::Altar {
            align: Alignment::Lawful,
        },
        Tile::HighAltar {
            align: Alignment::Neutral,
        },
        Tile::Drawbridge { open: true },
        Tile::Drawbridge { open: false },
        Tile::Moat,
        Tile::Pool,
        Tile::Ice { was_moat: false },
        Tile::Lava,
    ];
    let traps = TrapType::ALL;
    {
        let w = session.world_mut();
        for (i, tile) in tiles.into_iter().enumerate() {
            let c = Coord::new(1 + i, 2).unwrap();
            w.level.set_tile(c, tile);
            let saw = w.sight_of(c, None, None);
            w.level.last_seen.insert(c, saw);
        }
        for (i, trap_type) in traps.into_iter().enumerate() {
            let c = Coord::new(1 + i, 3).unwrap();
            w.level.set_tile(c, Tile::Room);
            w.level.traps.insert(
                c,
                TrapRecord {
                    tseen: true,
                    ..TrapRecord::new(trap_type, c)
                },
            );
            let saw = w.sight_of(c, None, None);
            w.level.last_seen.insert(c, saw);
        }
    }

    let mut tracker = SceneTracker::new();
    let scene = tracker.translate_session(&session, &[], &[]);
    assert_eq!(scene.check(), Ok(()));

    assert_eq!(
        scene.cell(Pos::new(1, 2)).unwrap().terrain,
        Some(Terrain::Rock)
    );
    assert_eq!(
        scene.cell(Pos::new(10, 2)).unwrap().terrain,
        Some(Terrain::Doorway)
    );
    assert!(matches!(
        scene.cell(Pos::new(12, 2)).unwrap().feature,
        Some(Feature::Stairs {
            up: true,
            branch: false
        })
    ));
    assert_eq!(
        scene.cell(Pos::new(1, 3)).unwrap().trap,
        Some(Trap::ArrowTrap)
    );
    assert_eq!(scene.cell(Pos::new(18, 3)).unwrap().trap, Some(Trap::Web));
}

/// A blow of a real step comes with the scene after it, once, where its target stood.
#[test]
fn a_blow_that_lands_is_an_effect_of_one_scene() {
    let mut session = AgentSession::new(42).unwrap();
    let hero = session.world().hero_coord();
    let near = Coord::new(hero.x + 1, hero.y).unwrap();
    session.world_mut().level.set_tile(near, Tile::Room);
    let others: Vec<_> = {
        let w = session.world();
        let ids = w.arena.actors.iter().map(|(id, _)| id);
        ids.filter(|id| *id != w.player_id).collect()
    };
    for id in others {
        session.world_mut().arena.actors.remove(id);
    }
    let jackal = spawn_jackal(&mut session, near);
    let mut tracker = SceneTracker::new();
    let mut last = tracker.translate_session(&session, &[], &[]);
    let landed = |s: &AgentSession| {
        let on = |e: &GameEvent| matches!(e, GameEvent::AttackLanded { target, .. } if *target == jackal);
        s.last_events.iter().any(on)
    };
    for _ in 0..40 {
        session.step(ActionAst::Move(Direction::East)).unwrap();
        let scene = tracker.translate_session(&session, &[], &[]);
        assert_eq!(scene.check(), Ok(()));
        assert_eq!(check_pair(&last, &scene), Ok(()));
        let blow = |e: &Effect| matches!(e, Effect::Strike { at, .. } if *at == Pos::new(near.x as u16, near.y as u16));
        assert_eq!(scene.effects.iter().any(blow), landed(&session));
        last = tracker.translate_session(&session, &[], &[]);
        assert!(
            last.effects.is_empty(),
            "a scene drawn again has no effects"
        );
        if landed(&session) {
            return;
        }
    }
    panic!("forty blows and none landed");
}

/// A thrown thing flies in the one scene after the throw, with the look it has in the pack.
#[test]
fn a_thrown_thing_flies_in_one_scene() {
    let mut session = AgentSession::new(42).unwrap();
    let hero = session.world().hero_coord();
    // nobody it could meet at once
    let me = session.world().player_id;
    session.world_mut().arena.actors.retain(|id, _| id == me);
    for x in hero.x + 1..=hero.x + 3 {
        let at = Coord::new(x, hero.y).unwrap();
        session.world_mut().level.set_tile(at, Tile::Room);
    }
    let mut tracker = SceneTracker::new();
    let before = tracker.translate_session(&session, &[], &[]);
    let held = &before.hud.inventory[0].look;
    session
        .step(ActionAst::Throw {
            item: 0,
            count: None,
            shotlimit: None,
            dir: Some(Direction::East),
        })
        .unwrap();
    let scene = tracker.translate_session(&session, &[], &[]);
    assert_eq!(scene.check(), Ok(()));
    assert_eq!(check_pair(&before, &scene), Ok(()));
    let mut flights = scene.effects.iter().filter_map(|e| match e {
        Effect::Flight { look, path } => Some((look, path)),
        _ => None,
    });
    let (look, path) = flights
        .next()
        .unwrap_or_else(|| panic!("{:?}", session.last_events));
    assert_eq!(look, held);
    assert_eq!(path[0], Pos::new(hero.x as u16 + 1, hero.y as u16));
    let again = tracker.translate_session(&session, &[], &[]);
    assert!(again.effects.is_empty(), "once");
}
