//! What a step drew for a moment, as the effects of a scene: rays, blasts, flights and blows.
//!
//! The engine gives a ray's and a blast's squares only as far as the hero saw them. A blow is
//! told when she sees the square and knew who stood there, before the step or after it: the
//! messages say as much. How much it hurt is never told. Who struck is told of a creature she
//! sees after the step.

use std::collections::HashMap;

use nethacked_arena::ActorId;
use nethacked_dungeon::SeenObject;
use nethacked_scene::{Blast, Effect, Look, Pos, Ray};
use nethacked_sim::{Coord, GameEvent, COLNO, ROWNO};

use crate::scene::pos;

/// Whom the hero saw, and where, before the step and after it.
pub(crate) struct Sight<'a> {
    pub hero: (ActorId, Coord),
    pub before: &'a HashMap<ActorId, Coord>,
    pub now: &'a HashMap<ActorId, Coord>,
    /// The track of each she sees now.
    pub tracks: &'a HashMap<ActorId, u32>,
    /// Whether she sees a square now.
    pub sees: &'a dyn Fn(Coord) -> bool,
    /// What she wears on her feet, as it looks.
    pub boots: Option<Look>,
    /// How an object looks to her.
    pub look: &'a dyn Fn(&SeenObject) -> Look,
}

impl Sight<'_> {
    /// Where a blow at `target` lands, if she knows of it.
    fn place(&self, target: ActorId) -> Option<Coord> {
        if target == self.hero.0 {
            return Some(self.hero.1);
        }
        let seen = self.now.get(&target).or_else(|| self.before.get(&target));
        seen.copied().filter(|&c| (self.sees)(c))
    }

    /// `who` strikes at `at`, hit or miss. The hero's own blows have events of their own, and
    /// what hurts from afar is no blow.
    fn lunge(&self, who: ActorId, at: Option<Coord>) -> Option<Effect> {
        let (track, from, at) = (self.tracks.get(&who)?, self.now.get(&who)?, pos(at?));
        pos(*from)
            .touches(at)
            .then_some(Effect::Lunge { track: *track, at })
    }
}

/// The kind of ray of C's zap glyph, `(beam << 2) | dir`.
// C: zap.c:45-52 (ZT_MAGIC_MISSILE to ZT_ACID)
fn ray(glyph: u8) -> Ray {
    match glyph >> 2 {
        0 => Ray::MagicMissile,
        1 => Ray::Fire,
        2 => Ray::Cold,
        3 => Ray::Sleep,
        4 => Ray::Death,
        5 => Ray::Lightning,
        6 => Ray::PoisonGas,
        _ => Ray::Acid,
    }
}

// C: display.h (enum explosion_types)
fn blast(expltype: u8) -> Blast {
    match expltype {
        0 => Blast::Dark,
        1 => Blast::Noxious,
        2 => Blast::Muddy,
        3 => Blast::Wet,
        4 => Blast::Magical,
        5 => Blast::Fiery,
        _ => Blast::Frosty,
    }
}

/// A ray's squares as beams: a new one where the ray went out of sight and came back.
fn beams(squares: &[(Coord, u8)]) -> Vec<Effect> {
    let mut out: Vec<Effect> = Vec::new();
    for &(c, glyph) in squares {
        let (at, kind) = (pos(c), ray(glyph));
        match out.last_mut() {
            Some(Effect::Beam { ray, path })
                if *ray == kind && path.last().is_some_and(|p| p.touches(at)) =>
            {
                path.push(at);
            }
            _ => out.push(Effect::Beam {
                ray: kind,
                path: vec![at],
            }),
        }
    }
    out
}

/// An object's flight: a new one where it went out of sight and came back.
fn flights(look: &Look, squares: &[Coord]) -> Vec<Effect> {
    let mut paths: Vec<Vec<Pos>> = Vec::new();
    for at in squares.iter().map(|&c| pos(c)) {
        match paths.last_mut() {
            Some(path) if path.last().is_some_and(|p| p.touches(at)) => path.push(at),
            _ => paths.push(vec![at]),
        }
    }
    let flight = |path| Effect::Flight {
        look: look.clone(),
        path,
    };
    paths.into_iter().map(flight).collect()
}

/// The middle of a blast, from any square of it and its part: 0 to 8, a row at a time.
fn middle((c, part): (Coord, u8)) -> Option<Pos> {
    let x = (c.x + 1).checked_sub(usize::from(part % 3))?;
    let y = (c.y + 1).checked_sub(usize::from(part / 3))?;
    (x < COLNO && y < ROWNO).then(|| Pos::new(x as u16, y as u16))
}

/// The hero at `at` is hurt by what is told last, or by nothing drawn. What hurts twice is
/// felt once.
fn hurt(out: &mut Vec<Effect>, at: Pos) {
    let felt = Effect::Strike { at, lethal: false };
    // A ray is as many beams as she saw parts of it: the first to pass her is the one.
    let beam = |e: &Effect| matches!(e, Effect::Beam { .. });
    let ray = out.iter().rposition(|e| !beam(e)).map_or(0, |i| i + 1);
    let passes = |e: &Effect| e.squares().contains(&at);
    if let Some(n) = out[ray..].iter().position(passes) {
        return out.insert(ray + n + 1, felt);
    }
    if matches!(out[..ray].last(), Some(Effect::Strike { at: last, .. }) if *last == at) {
        return;
    }
    // C shows a missile no nearer than next to whom it hits.
    if let Some(Effect::Flight { path, .. }) = out.last_mut() {
        if path.last().is_some_and(|p| *p != at && p.touches(at)) {
            path.push(at);
        }
    }
    out.push(felt);
}

/// The effects of a step's events, in order.
pub(crate) fn effects_of(events: &[GameEvent], sight: &Sight) -> Vec<Effect> {
    let mut out = Vec::new();
    for e in events {
        match e {
            GameEvent::RayDrawn { squares } => out.extend(beams(squares)),
            GameEvent::ExplosionDrawn { expltype, squares } => {
                let at = squares.first().and_then(|&s| middle(s));
                out.extend(at.map(|at| Effect::Explosion {
                    blast: blast(*expltype),
                    at,
                }));
            }
            GameEvent::FlightDrawn { object, squares } => {
                let look = object.seen().map(sight.look);
                out.extend(look.iter().flat_map(|look| flights(look, squares)));
            }
            GameEvent::BlowSwung { at, off } => out.push(Effect::Swing {
                at: pos(*at),
                off: *off,
            }),
            GameEvent::KickSwung { at } => out.push(Effect::Kick {
                at: pos(*at),
                boots: sight.boots.clone(),
            }),
            GameEvent::KickLanded { at, lethal } if (sight.sees)(*at) => {
                out.push(Effect::Strike {
                    at: pos(*at),
                    lethal: *lethal,
                });
            }
            GameEvent::HeroHurt => hurt(&mut out, pos(sight.hero.1)),
            GameEvent::BlowWide { attacker, at } => out.extend(sight.lunge(*attacker, Some(*at))),
            GameEvent::AttackMissed { attacker, target } => {
                out.extend(sight.lunge(*attacker, sight.place(*target)));
            }
            GameEvent::AttackLanded {
                attacker,
                target,
                lethal,
                ..
            } => {
                let at = sight.place(*target);
                out.extend(sight.lunge(*attacker, at));
                out.extend(at.map(|c| Effect::Strike {
                    at: pos(c),
                    lethal: *lethal,
                }));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_dungeon::SeenShape;
    use nethacked_sim::Flown;
    use nethacked_types::ItemClass;

    /// Some creature: a key of the slot map, as serde writes one.
    fn id(n: u32) -> ActorId {
        serde_json::from_value(serde_json::json!({ "idx": n, "version": 1 })).unwrap()
    }

    fn at(x: usize, y: usize) -> Coord {
        Coord::new_unchecked(x, y)
    }

    fn of(events: &[GameEvent], before: &[(ActorId, Coord)]) -> Vec<Effect> {
        let before = before.iter().copied().collect();
        let sight = Sight {
            hero: (id(1), at(5, 5)),
            before: &before,
            now: &HashMap::new(),
            tracks: &HashMap::new(),
            sees: &|c| c.y < 10,
            boots: None,
            look: &|o| Look::new(format!("obj:weapon:{}", o.name), ')', 7),
        };
        effects_of(events, &sight)
    }

    #[test]
    fn a_ray_seen_in_two_pieces_is_two_beams() {
        let fire = (1 << 2) | 1;
        let squares = [3, 4, 4, 8, 9].map(|x| (at(x, 2), fire)).to_vec();
        let got = of(&[GameEvent::RayDrawn { squares }], &[]);
        let beam = |xs: &[u16]| Effect::Beam {
            ray: Ray::Fire,
            path: xs.iter().map(|&x| Pos::new(x, 2)).collect(),
        };
        assert_eq!(got, [beam(&[3, 4, 4]), beam(&[8, 9])]);
    }

    #[test]
    fn a_flight_out_of_sight_for_a_while_is_two_flights() {
        let dart = SeenObject {
            definition: None,
            name: "dart".into(),
            class: ItemClass::Weapon,
            shape: SeenShape::Object,
            corpsenm: None,
            generic: false,
            state: Default::default(),
            pile: false,
        };
        let event = |object| GameEvent::FlightDrawn {
            object,
            squares: [3, 4, 8].map(|x| at(x, 2)).to_vec(),
        };
        let flight = |xs: &[u16]| Effect::Flight {
            look: Look::new("obj:weapon:dart", ')', 7),
            path: xs.iter().map(|&x| Pos::new(x, 2)).collect(),
        };
        let got = of(&[event(Flown::new(dart))], &[]);
        assert_eq!(got, [flight(&[3, 4]), flight(&[8])]);
        // read back from JSON, it has no look to show
        assert_eq!(of(&[event(Flown::default())], &[]), []);
    }

    #[test]
    fn a_blast_seen_in_part_keeps_its_middle() {
        for (part, x, y) in [(0, 9, 9), (4, 10, 10), (5, 11, 10), (6, 9, 11)] {
            let squares = vec![(at(x, y), part)];
            let e = GameEvent::ExplosionDrawn {
                expltype: 5,
                squares,
            };
            let want = Effect::Explosion {
                blast: Blast::Fiery,
                at: Pos::new(10, 10),
            };
            assert_eq!(of(&[e], &[]), [want]);
        }
    }

    #[test]
    fn a_blow_on_what_she_never_saw_is_not_told() {
        let hit = |target: u32| GameEvent::AttackLanded {
            attacker: id(9),
            target: id(target),
            damage: 7,
            lethal: true,
        };
        let strike = |x, y| Effect::Strike {
            at: Pos::new(x, y),
            lethal: true,
        };
        // The fourth was in sight, but died where she sees no more.
        let seen = [(id(2), at(6, 5)), (id(4), at(6, 12))];
        assert_eq!(
            of(&[hit(2), hit(3), hit(4), hit(1)], &seen),
            [strike(6, 5), strike(5, 5)]
        );
    }
}
