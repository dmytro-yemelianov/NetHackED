//! Shared implementation of the currently supported selected and legacy wands.
//! Authorities expose bounded domain facts and legal wand operations separately.
//! Not modelled (M5): `learnwand` for the effects the engine lacks: `zap_dig`,
//! `zapyourself`, `zap_updown`, `zap_steed`, `bhito`, `bhitpile`, and the other
//! wands of `zapnodir`, `bhitm` and `zap_map`.
pub(super) mod creation;
#[cfg(feature = "owner-runtime")]
pub(crate) use creation::{spawn_at, tile_placement};
mod effects;
pub mod ports;
mod usage_fee;
use crate::GameEvent;
use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId, WandDir};
use nethacked_types::{Buc, Coord, Direction, DoorState, ItemClass, Tile, COLNO, ROWNO};
use ports::*;
use rand::Rng;

#[derive(Debug, PartialEq, Eq)]
pub enum WandError<E> {
    Authority(E),
    Timer(crate::object_timers::ObjectTimerError),
}
impl<E> From<E> for WandError<E> {
    fn from(error: E) -> Self {
        Self::Authority(error)
    }
}
/// Failure retains only the ordered events already emitted. Applied port
/// mutations and successful draws are never rolled back or replayed.
#[derive(Debug)]
pub struct WandFailure<E> {
    pub error: WandError<E>,
    pub events: Vec<GameEvent>,
}

#[derive(Clone, Copy)]
pub enum Selection {
    First,
    Selected {
        index: u32,
        expected: Option<ItemId>,
    },
}
fn message(text: impl Into<String>) -> Vec<GameEvent> {
    vec![GameEvent::LogMessage { text: text.into() }]
}

/// C `WAND_WREST_CHANCE` (hack.h:1411): the zero-charge wrest bound.
const WAND_WREST_CHANCE: u32 = 121;

/// C `weffects`: the wands whose zap is `ubuzz`. The wand of digging is a
/// ray too, but its `zap_dig` is not modelled (M5).
fn is_buzz(kind: ItemKindId) -> bool {
    matches!(
        kind,
        ItemKindId::WAN_MAGIC_MISSILE
            | ItemKindId::WAN_FIRE
            | ItemKindId::WAN_COLD
            | ItemKindId::WAN_SLEEP
            | ItemKindId::WAN_DEATH
            | ItemKindId::WAN_LIGHTNING
    )
}

#[allow(clippy::too_many_arguments)]
pub fn try_zap<E>(
    selection: Selection,
    player_id: ActorId,
    dir: Direction,
    energy: u32,
    objects: &mut impl TryObjects<E>,
    actors: &mut impl TryActors<E>,
    geography: &mut impl TryGeography<E>,
    hero: &mut impl TryHero<E>,
    clock: &mut impl TryClock<E>,
    rng: &mut impl Random<E>,
    session: &Session<'_>,
) -> Result<Vec<GameEvent>, WandFailure<E>> {
    try_zap_with_survivor(
        selection, player_id, dir, energy, objects, actors, geography, hero, clock, rng, session,
    )
    .map(|outcome| outcome.events)
}

#[derive(Debug)]
pub struct WandOutcome {
    pub events: Vec<GameEvent>,
    pub survivor: Option<ItemId>,
    /// The cursed wand blew up (zap.c:2647): the caller owns the remaining
    /// backfire body (text, damage, retirement, exercise, time). `survivor`
    /// is `None` and no time was spent.
    pub backfire: Option<Backfire>,
    /// The Rust-only backfire preflight refused the zap before any charge,
    /// draw or time; the refusal line is already in `events`.
    pub refusal: Option<WandRefusal>,
}

/// A successful cursed backfire roll after a successful charge. The caller
/// must compose the rest of C `backfire()` (zap.c:2604-2614, 2649-2652).
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backfire {
    /// The exploding wand's generation-checked identity.
    pub wand: ItemId,
    /// The charge after the successful zap (C `otmp->spe` at zap.c:2611).
    pub post_charge: i8,
}

/// Rust-only typed refusal of a zap (C has no such refusal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WandRefusal {
    /// The backfire-eligible wand could not be retired consistently.
    BackfireRetirement(crate::billing::BillError),
}

#[allow(clippy::too_many_arguments)]
pub fn try_zap_with_survivor<E>(
    selection: Selection,
    player_id: ActorId,
    dir: Direction,
    energy: u32,
    objects: &mut impl TryObjects<E>,
    actors: &mut impl TryActors<E>,
    geography: &mut impl TryGeography<E>,
    hero: &mut impl TryHero<E>,
    clock: &mut impl TryClock<E>,
    rng: &mut impl Random<E>,
    session: &Session<'_>,
) -> Result<WandOutcome, WandFailure<E>> {
    let mut events = Vec::new();
    let mut survivor = None;
    let mut backfire = None;
    let mut refusal = None;
    let result = (|| -> Result<(), WandError<E>> {
        // C zap.c:2636-2637 `check_capacity` (hack.c:4399-4409), ahead of
        // the selection: one line, no charge, draw, time or billing.
        if hero.overtaxed()? {
            events.extend(message("You can't do that while carrying so much stuff."));
            return Ok(());
        }
        let wid = match selection {
            Selection::First => {
                if actors.actor(player_id)?.is_none() {
                    return Ok(());
                }
                let mut first = None;
                for id in objects.carried(player_id)? {
                    if objects
                        .object(id)?
                        .is_some_and(|item| item.class == ItemClass::Wand)
                    {
                        first = Some(id);
                        break;
                    }
                }
                let Some(id) = first else {
                    events.extend(message("You have no wand to zap."));
                    return Ok(());
                };
                id
            }
            Selection::Selected { index, expected } => {
                let carried = objects.carried(player_id)?;
                let Some(wid) = usize::try_from(index)
                    .ok()
                    .and_then(|i| carried.get(i))
                    .copied()
                else {
                    events.extend(message("You don't have that object."));
                    return Ok(());
                };
                if expected.is_some_and(|id| id != wid) {
                    events.extend(message("You don't have that object."));
                    return Ok(());
                }
                let Some(item) = objects.object(wid)? else {
                    events.extend(message("You don't have that object."));
                    return Ok(());
                };
                if item.class != ItemClass::Wand {
                    events.extend(message("That is a silly thing to zap."));
                    return Ok(());
                }
                wid
            }
        };
        let Some(player) = actors.actor(player_id)? else {
            return Ok(());
        };
        let Some(wand) = objects.object(wid)? else {
            return Ok(());
        };
        // Explicit identities never fall back to display names or static tables.
        let definition = match &wand.definition {
            Some(identity) => {
                let Some(def) = session.ruleset.item_for_definition(identity) else {
                    events.extend(message(
                        "You cannot zap that wand: its definition is unavailable.",
                    ));
                    return Ok(());
                };
                Some(def)
            }
            None => session.ruleset.item(&wand.name),
        };
        let resolved_id = definition.and_then(|def| def.id);
        let effect_name = if wand.definition.is_some() {
            definition.map(|def| def.name.clone())
        } else {
            None
        };
        // The source signed charge law (zap.c:2514-2522) applies to every
        // valid wand only on the production routes, where the algorithm
        // samples the wrest draw itself; false on every other port.
        let prescribed = objects.source_charge_policy() && objects.prescribes_charge_draw();
        // Rust-only backfire preflight, before any charge, draw or time: a
        // backfire-eligible wand must be retirable before it can explode.
        // C reaches the backfire roll (zap.c:2647) after a positive charge
        // or, where the signed law applies, after a zero-charge wrest
        // (zap.c:2516-2520); a negative wand never reaches it.
        if objects.backfire_policy()
            && wand.buc == Buc::Cursed
            && (wand.enchantment > 0 || (wand.enchantment == 0 && prescribed))
        {
            if let Err(error) = objects.backfire_preflight(wid)? {
                refusal = Some(WandRefusal::BackfireRetirement(error));
                events.extend(message(
                    "You cannot zap that wand: its accounting is inconsistent.",
                ));
                return Ok(());
            }
        }
        if wand.enchantment > 0 {
            usage_fee::check_unpaid_usage(
                wid,
                wand.enchantment,
                objects,
                hero,
                rng,
                session,
                &mut events,
            )?;
        }
        // A zero-charge wand reaches the creation only after a wrest (the
        // zero-fail branch returns below).
        let ordinary_creation = wand.buc == Buc::Uncursed
            && (wand.enchantment > 0 || (wand.enchantment == 0 && prescribed))
            && resolved_id == Some(ItemKindId::WAN_CREATE_MONSTER)
            && !hero.polymorphed()?
            && !matches!(
                geography.tile(player.coord)?,
                Tile::Pool { frozen: false } | Tile::Moat
            );
        let charge = if prescribed {
            // C `zappable` (zap.c:2514-2522): `rn2(WAND_WREST_CHANCE)` is
            // drawn only when spe == 0 (zap.c:2516, hack.h:1411).
            let wrest = if wand.enchantment == 0 {
                Some(rng.sample(WandDraw::Below(WAND_WREST_CHANCE))?)
            } else {
                None
            };
            let attempt =
                match nethacked_core::artifacts_wands::wand_charge_attempt(wand.enchantment, wrest)
                {
                    Ok(attempt) => attempt,
                    Err(error) => unreachable!("wrest draw matches the charge sign: {error:?}"),
                };
            // zap.c:2520 `wand->spe--`, including 0 -> -1 after a wrest.
            if let nethacked_core::artifacts_wands::WandChargeAttempt::Ready { spe, .. } = attempt {
                objects.spend_positive_charge(wid, spe)?;
            }
            Some(attempt)
        } else if objects.source_charge_policy() {
            let supported = wand.buc == Buc::Uncursed
                && resolved_id == Some(ItemKindId::WAN_FIRE)
                && !hero.polymorphed()?
                && !matches!(
                    geography.tile(player.coord)?,
                    Tile::Pool { frozen: false } | Tile::Moat | Tile::Lava
                )
                && matches!(
                    dir,
                    Direction::North
                        | Direction::NorthEast
                        | Direction::East
                        | Direction::SouthEast
                        | Direction::South
                        | Direction::SouthWest
                        | Direction::West
                        | Direction::NorthWest
                );
            objects.charge_attempt(wid, wand.enchantment, supported)?
        } else {
            None
        };
        let (wand_name, post_charge) = if let Some(charge) = charge {
            match charge {
                nethacked_core::artifacts_wands::WandChargeAttempt::Ready { spe, wrested } => {
                    survivor = Some(wid);
                    if wrested {
                        events.extend(message("You wrest one last charge from the worn-out wand."));
                    }
                    (effect_name.unwrap_or(wand.name), spe)
                }
                nethacked_core::artifacts_wands::WandChargeAttempt::Unzappable { spe } => {
                    if spe < 0 {
                        survivor = Some(wid);
                    }
                    events.extend(message("Nothing happens."));
                    clock.hero_act()?;
                    return Ok(());
                }
            }
        } else if wand.enchantment > 0 {
            let Ok(nethacked_core::artifacts_wands::WandChargeAttempt::Ready { spe, .. }) =
                nethacked_core::artifacts_wands::wand_charge_attempt(wand.enchantment, None)
            else {
                return Ok(());
            };
            objects.spend_positive_charge(wid, spe)?;
            survivor = Some(wid);
            (effect_name.unwrap_or(wand.name), spe)
        } else {
            events.extend(message(nethacked_i18n::Messages::wand_empty(
                session.locale,
            )));
            clock.hero_act()?;
            return Ok(());
        };
        // C zap.c:2647 `obj->cursed && !rn2(WAND_BACKFIRE_CHANCE)`, reached
        // only after a successful charge. The caller owns the body and time.
        if objects.backfire_policy()
            && wand.buc == Buc::Cursed
            && rng.sample(WandDraw::Below(100))? == 0
        {
            survivor = None;
            backfire = Some(Backfire {
                wand: wid,
                post_charge,
            });
            return Ok(());
        }
        // C dozap: "." with a directional wand is `zapyourself` (M5), every
        // other zap is `weffects`, which starts with `exercise(A_WIS, TRUE)`
        // (zap.c:3436). not modelled: the wand of nothing's direction is
        // drawn per game (o_init.c:234); this is its catalog one
        let nodir = definition.and_then(|def| def.wand_dir) == Some(WandDir::NoDir);
        if nodir || dir != Direction::None {
            usage_fee::exercise_wisdom(hero, rng)?;
        }
        if ordinary_creation {
            match creation::try_create_by_hero(
                player_id, objects, actors, geography, hero, clock, rng, session,
            )? {
                Ok(made) => {
                    for id in made {
                        geography.disclose(Disclosure::Created(id))?;
                    }
                }
                Err(text) => events.extend(message(text)),
            }
            clock.hero_act()?;
            return Ok(());
        }
        if wand_name.contains("secret door") {
            let mut revealed = 0;
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let nx = player.coord.x as i32 + dx;
                    let ny = player.coord.y as i32 + dy;
                    if nx >= 0
                        && nx < COLNO as i32
                        && ny >= 0
                        && ny < ROWNO as i32
                        && geography
                            .reveal_secret_door(Coord::new_unchecked(nx as usize, ny as usize))?
                    {
                        revealed += 1;
                    }
                }
            }
            events.extend(message(if revealed > 0 {
                nethacked_i18n::Messages::secret_doors_found(revealed, session.locale)
            } else {
                "You feel a tingling sensation, but sense no hidden doors.".into()
            }));
            geography.disclose(Disclosure::SecretDoors)?;
            clock.hero_act()?;
            return Ok(());
        }
        let path = geography.trajectory(player.coord, dir, energy)?;
        events.push(GameEvent::BeamPropagated { path: path.clone() });
        if dir != Direction::None && resolved_id.is_some_and(is_buzz) {
            geography.disclose(Disclosure::Ray)?;
        }
        let mut hit_coords = path;
        let (dx, dy) = dir.delta();
        if dx != 0 || dy != 0 {
            let last = hit_coords.last().copied().unwrap_or(player.coord);
            let tx = last.x as i32 + dx as i32;
            let ty = last.y as i32 + dy as i32;
            if tx >= 0 && tx < COLNO as i32 && ty >= 0 && ty < ROWNO as i32 {
                hit_coords.push(Coord::new_unchecked(tx as usize, ty as usize));
            }
        }
        for coord in hit_coords {
            let tile = geography.tile(coord)?;
            if wand_name.contains("striking") {
                if matches!(tile, Tile::Drawbridge { .. }) {
                    let _ = nethacked_core::endgame::destroy_drawbridge();
                    geography.collapse_drawbridge(coord)?;
                    geography.disclose(Disclosure::DrawbridgeDestroyed)?;
                    events.extend(message(nethacked_i18n::Messages::drawbridge_collapse(
                        session.locale,
                    )));
                    break;
                } else if let Tile::Door { state, .. } = tile {
                    // lock.c doorlock: only a closed door breaks
                    if matches!(state, DoorState::Closed | DoorState::Locked) {
                        geography.disclose(Disclosure::DoorBroken(coord))?;
                    }
                    geography.break_door(coord)?;
                    events.extend(message(nethacked_i18n::Messages::door_splinters(
                        session.locale,
                    )));
                }
            } else if wand_name.contains("cold") && matches!(tile, Tile::Pool { .. }) {
                geography.freeze_pool(coord)?;
                events.extend(message(nethacked_i18n::Messages::pool_frozen(
                    session.locale,
                )));
            }
            if let Some(target_id) = actors.at(coord)? {
                if target_id != player_id {
                    let damage = if wand_name.contains("death") {
                        100
                    } else if wand_name.contains("cold") {
                        18
                    } else {
                        12
                    };
                    if let Some(target) = actors.actor(target_id)? {
                        if wand_name.contains("digging") || wand_name.contains("teleport") {
                            events.extend(message(format!(
                                "The {} has no effect on {}.",
                                wand_name, target.name
                            )));
                        } else if wand_name.contains("polymorph") {
                            if !target.is_unique && !target.is_player {
                                if let Some(def) = session
                                    .ruleset
                                    .monster_by_id(nethacked_data::MonsterSpeciesId::GOBLIN)
                                {
                                    actors.polymorph(target_id, def)?;
                                }
                                let Some(target) = actors.actor(target_id)? else {
                                    return Ok(());
                                };
                                let name = target.name;
                                events.extend(message(format!("The monster turns into a {name}!")));
                                geography.disclose(Disclosure::Polymorphed(coord))?;
                            } else {
                                events.extend(message("The monster shudders but is unaffected."));
                            }
                        } else if let Some(lethal) = actors.damage(target_id, damage)? {
                            events.push(GameEvent::AttackLanded {
                                attacker: player_id,
                                target: target_id,
                                damage,
                                lethal,
                            });
                            if wand_name.contains("striking") {
                                geography.disclose(Disclosure::Struck(coord))?;
                            }
                        }
                    }
                    if actors.actor(target_id)?.is_some_and(|t| t.is_dead) {
                        let name = actors
                            .actor(target_id)?
                            .map(|a| a.name)
                            .unwrap_or_else(|| "The monster".into());
                        events.extend(message(format!("{name} is destroyed by the wand beam!")));
                        effects::killed(
                            player_id,
                            target_id,
                            objects,
                            actors,
                            hero,
                            clock,
                            rng,
                            session,
                            &mut events,
                        )?;
                    }
                    if !wand_name.contains("digging")
                        && actors.actor(target_id)?.is_some_and(|t| !t.is_dead)
                    {
                        effects::anger(
                            player_id,
                            target_id,
                            actors,
                            geography,
                            hero,
                            clock,
                            rng,
                            session,
                            &mut events,
                        )?;
                    }
                    break;
                }
            }
        }
        clock.hero_act()?;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(WandOutcome {
            events,
            survivor,
            backfire,
            refusal,
        }),
        Err(error) => Err(WandFailure { error, events }),
    }
}

/// Compatibility entrypoint delegates to the single fallible algorithm.
#[allow(clippy::too_many_arguments)]
pub fn zap(
    selection: Selection,
    player_id: ActorId,
    dir: Direction,
    energy: u32,
    objects: &mut impl Objects,
    actors: &mut impl Actors,
    geography: &mut impl Geography,
    hero: &mut impl Hero,
    clock: &mut impl Clock,
    rng: &mut impl Rng,
    session: &Session<'_>,
) -> Vec<GameEvent> {
    zap_with_survivor(
        selection, player_id, dir, energy, objects, actors, geography, hero, clock, rng, session,
    )
    .events
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn zap_with_survivor(
    selection: Selection,
    player_id: ActorId,
    dir: Direction,
    energy: u32,
    objects: &mut impl Objects,
    actors: &mut impl Actors,
    geography: &mut impl Geography,
    hero: &mut impl Hero,
    clock: &mut impl Clock,
    rng: &mut impl Rng,
    session: &Session<'_>,
) -> WandOutcome {
    match try_zap_with_survivor(
        selection,
        player_id,
        dir,
        energy,
        &mut InfalliblePort(objects),
        &mut InfalliblePort(actors),
        &mut InfalliblePort(geography),
        &mut InfalliblePort(hero),
        &mut InfalliblePort(clock),
        &mut InfalliblePort(rng),
        session,
    ) {
        Ok(outcome) => outcome,
        Err(WandFailure {
            error: WandError::Authority(error),
            ..
        }) => match error {},
        Err(WandFailure {
            error: WandError::Timer(error),
            ..
        }) => panic!("death corpse deadline fits the world clock: {error:?}"),
    }
}
