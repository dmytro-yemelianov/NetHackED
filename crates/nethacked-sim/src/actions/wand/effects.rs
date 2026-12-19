//! Existing death and anger consequences expressed through separate authorities.
use super::WandError;
use super::{creation::birth_context, ports::*};
use crate::{object_timers::*, progress::experience, GameEvent};
use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation};
use nethacked_core::{alignlim, QuestProgress};
use nethacked_data::{ItemKindId, MonsterDef, MonsterSound, MonsterSpeciesId};
use nethacked_types::{Alignment, Buc};

/// C `xkilled`'s `more_experienced`; the level (`newexplevel`) follows the
/// zap in `wand_legacy::zap`.
fn award_experience<E>(
    victim: &ActorRecord,
    hero: &mut impl TryHero<E>,
    session: &Session<'_>,
) -> Result<(), WandError<E>> {
    let Some(def) = session.ruleset.monster_for_actor(victim) else {
        return Ok(());
    };
    hero.credit_experience(experience(
        victim.level,
        victim.ac,
        def.speed,
        &def.attacks,
        nethacked_data::mondata::extra_nasty(def),
        def.id == Some(MonsterSpeciesId::MAIL_DAEMON),
    ))?;
    Ok(())
}
fn attach<E>(
    tree: nethacked_data::containers::GeneratedItem,
    location: ItemLocation,
    objects: &mut impl TryObjects<E>,
    clock: &mut impl TryClock<E>,
) -> Result<ItemId, WandError<E>> {
    use nethacked_data::corpses::{CorpseTimeoutRecipe as Recipe, CorpseTimerOperation as Op};
    let mut tree = tree;
    tree.item.location = location;
    let id = objects.insert_generated(tree.item)?;
    if tree.corpse_timer_operations.is_empty() {
        if let Some(recipe) = tree.corpse_timeout {
            tree.corpse_timer_operations.push(Op::Start(recipe));
        }
    }
    let target = ObjectTimerTarget::Active(id);
    for operation in tree.corpse_timer_operations {
        match operation {
            Op::Cancel => clock.cancel_corpse_timers(target)?,
            Op::Start(recipe) => {
                let (sampled_at, delay, kind) = match recipe {
                    Recipe::Rot { sampled_at, delay } => {
                        (sampled_at, delay, ObjectTimerKind::RotCorpse)
                    }
                    Recipe::Revive { sampled_at, delay } => {
                        (sampled_at, delay, ObjectTimerKind::ReviveMonster)
                    }
                    Recipe::UnsupportedRider => continue,
                };
                clock
                    .start_corpse_timer(
                        target,
                        kind,
                        sampled_at.checked_add_signed(delay),
                        objects,
                    )?
                    .map_err(WandError::Timer)?;
            }
        }
    }
    if objects.frozen(id)? {
        clock.cancel_corpse_timers(target)?;
    }
    for child in tree.contents {
        attach(child, ItemLocation::InContainer(id), objects, clock)?;
    }
    Ok(id)
}
/// Which quest or temple role the victim of `killed` has; each picks one
/// branch of the alignment, favor and luck penalties in `kill_alignment`.
struct KillRole {
    leader: bool,
    align_nemesis: bool,
    guardian: bool,
    priest: bool,
}
/// The penalties for killing the quest leader, and the turning of the
/// peaceful guardians against the hero.
fn kill_quest_leader<E>(
    player: ActorId,
    guardian_name: &str,
    limit: i32,
    actors: &mut impl TryActors<E>,
    hero: &mut impl TryHero<E>,
    events: &mut Vec<GameEvent>,
    session: &Session<'_>,
) -> Result<(), WandError<E>> {
    let penalty = -(hero.alignment_record()? + limit / 2);
    hero.adjust_alignment(penalty, limit)?;
    hero.adjust_favor(-7)?;
    hero.adjust_luck(-20)?;
    hero.mark_quest_leader_killed()?;
    events.push(GameEvent::LogMessage {
        text: nethacked_i18n::Messages::bad_idea(
            hero.quest_progress()? == QuestProgress::Completed,
            session.locale,
        )
        .into(),
    });
    for id in actors.guardians(guardian_name, true, session.ruleset)? {
        if id == player {
            continue;
        }
        if let Some(mon) = actors.actor(id)? {
            if mon.is_peaceful && !mon.is_tame {
                actors.make_hostile(id)?;
                hero.adjust_alignment(-1, limit)?;
            }
        }
    }
    Ok(())
}
/// The alignment, favor and luck consequences of a kill by victim role
/// (quest leader, nemesis, guardian, priest, pet, peaceful), as `killed`
/// applied them inline before.
#[allow(clippy::too_many_arguments)]
fn kill_alignment<E>(
    role: KillRole,
    player: ActorId,
    defender: &ActorRecord,
    def: Option<&MonsterDef>,
    guardian_name: &str,
    limit: i32,
    alignment: Alignment,
    actors: &mut impl TryActors<E>,
    hero: &mut impl TryHero<E>,
    events: &mut Vec<GameEvent>,
    session: &Session<'_>,
) -> Result<(), WandError<E>> {
    let KillRole {
        leader,
        align_nemesis,
        guardian,
        priest,
    } = role;
    if leader {
        kill_quest_leader(player, guardian_name, limit, actors, hero, events, session)?;
    } else if align_nemesis {
        if !hero.quest_leader_killed()? {
            hero.adjust_alignment(limit / 4, limit)?;
        }
    } else if guardian {
        hero.adjust_alignment(-(limit / 8), limit)?;
        hero.adjust_favor(-1)?;
        hero.adjust_luck(-4)?;
        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::bad_idea(true, session.locale).into(),
        });
    } else if priest {
        let coaligned = defender.alignment == alignment;
        hero.adjust_alignment(if coaligned { -2 } else { 2 }, limit)?;
        if coaligned {
            hero.clear_divine_protection()?;
        }
        if def.map(|m| m.maligntyp).unwrap_or(0) == nethacked_core::peace::A_NONE
            || defender.name.to_ascii_lowercase().contains("moloch")
        {
            hero.adjust_alignment(limit / 4, limit)?;
        }
    } else if defender.is_tame {
        hero.adjust_alignment(-15, limit)?;
        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::distant_thunder(false, session.locale),
        });
    } else if defender.is_peaceful {
        hero.adjust_alignment(-5, limit)?;
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn killed<E>(
    player: ActorId,
    defender_id: ActorId,
    objects: &mut impl TryObjects<E>,
    actors: &mut impl TryActors<E>,
    hero: &mut impl TryHero<E>,
    clock: &mut impl TryClock<E>,
    rng: &mut impl Random<E>,
    session: &Session<'_>,
    events: &mut Vec<GameEvent>,
) -> Result<(), WandError<E>> {
    let Some(defender) = actors.actor(defender_id)? else {
        return Ok(());
    };
    let def = session.ruleset.monster_for_actor(&defender);
    let spotted = !session.unspotted.contains(&defender_id);
    // not modelled: Hallucination, which the wand's session does not carry
    let view = crate::monnam::view_of(session.ruleset, &defender, spotted, !session.hero_blind);
    if objects.defers_kill_drops() && defender_id != player {
        // the hero's world: C's xkilled, after the zap and without this line
        crate::world::say(events, &crate::combat::you_kill(&view, def, session.locale));
        return Ok(objects.defer_kill_drop(KillDrop {
            defender,
            artifact: None,
        })?);
    }
    hero.record_kill()?;
    award_experience(&defender, hero, session)?;
    crate::world::say(events, &crate::combat::you_kill(&view, def, session.locale));
    if defender_id == player {
        return Ok(());
    }
    let quest = nethacked_core::get_role_quest_config_or_default(hero.role_name()?);
    let leader = defender.name.eq_ignore_ascii_case(quest.leader_name);
    let nemesis = defender.name.eq_ignore_ascii_case(quest.nemesis_name)
        || def.is_some_and(|m| m.msound == MonsterSound::Nemesis);
    let align_nemesis = def.is_some_and(|m| m.msound == MonsterSound::Nemesis);
    let guardian = defender.name.eq_ignore_ascii_case(quest.guardian_name)
        || def.is_some_and(|m| m.msound == MonsterSound::Guardian);
    let priest =
        def.is_some_and(|m| m.is_priest()) || defender.name.to_ascii_lowercase().contains("priest");
    let limit = alignlim(clock.turn()?);
    let alignment = actors
        .actor(player)?
        .map(|p| p.alignment)
        .unwrap_or(Alignment::Neutral);
    kill_alignment(
        KillRole {
            leader,
            align_nemesis,
            guardian,
            priest,
        },
        player,
        &defender,
        def,
        quest.guardian_name,
        limit,
        alignment,
        actors,
        hero,
        events,
        session,
    )?;
    hero.adjust_alignment(defender.malign, limit)?;
    if nemesis {
        hero.defeat_quest_nemesis()?;
        let artifact = match quest.role_name.to_lowercase().as_str() {
            "valkyrie" => ItemKindId::ART_ORB_OF_FATE,
            "wizard" => ItemKindId::ART_EYE_OF_THE_AETHIOPICA,
            "barbarian" => ItemKindId::ART_HEART_OF_AHRIMAN,
            "knight" => ItemKindId::ART_MAGIC_MIRROR_OF_MERLIN,
            "monk" => ItemKindId::ART_EYES_OF_THE_OVERWORLD,
            "rogue" => ItemKindId::ART_MASTER_KEY_OF_THIEVERY,
            "tourist" => ItemKindId::ART_YENDORIAN_EXPRESS_CARD,
            "healer" => ItemKindId::ART_STAFF_OF_AESCULAPIUS,
            _ => ItemKindId::ART_ORB_OF_DETECTION,
        };
        if let Some(item) = session.ruleset.create_item_record_by_id(
            artifact,
            ItemLocation::Floor(defender.coord),
            Buc::Blessed,
        ) {
            objects.insert_generated(item)?;
        }
        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::quest_nemesis_defeat(
                quest.nemesis_name,
                quest.artifact_name,
                session.locale,
            ),
        });
    }
    let (ctx, monster_ctx) = birth_context(
        actors.actor(player)?.as_ref(),
        clock.turn()?,
        session.branch,
        session.level_difficulty,
        false,
    );
    let gone = actors.genocide_filter()?;
    if let Some(corpse) = session.ruleset.try_create_initialized_corpse_for_actor(
        &defender,
        ItemLocation::Floor(defender.coord),
        ctx,
        &monster_ctx,
        |d| gone(&d.name, d.glyph),
        |n| rng.sample(WandDraw::Below(n)),
    )? {
        attach(corpse, ItemLocation::Floor(defender.coord), objects, clock)?;
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn anger<E>(
    player_id: ActorId,
    target_id: ActorId,
    actors: &mut impl TryActors<E>,
    geography: &mut impl TryGeography<E>,
    hero: &mut impl TryHero<E>,
    clock: &impl TryClock<E>,
    rng: &mut impl Random<E>,
    session: &Session<'_>,
    events: &mut Vec<GameEvent>,
) -> Result<(), WandError<E>> {
    let Some(target) = actors.actor(target_id)? else {
        return Ok(());
    };
    let Some(player) = actors.actor(player_id)? else {
        return Ok(());
    };
    let limit = alignlim(clock.turn()?);
    let engraving = geography
        .engraving(player.coord)?
        .filter(|e| e.text == "Elbereth");
    if let Some(e) = engraving.as_ref() {
        let arch = session.ruleset.monster_for_actor(&target);
        let exempt = nethacked_core::engraving::onscary_exempt(
            arch.is_some_and(|a| a.is_human),
            false,
            arch.is_some_and(|a| a.id == Some(MonsterSpeciesId::SHOPKEEPER)),
            false,
        );
        let scared = nethacked_core::engraving::is_elbereth_ward_active(
            Some(e),
            target.intrinsics.blind,
            target.is_unique,
            target.is_peaceful,
            exempt,
        );
        if scared || target.is_peaceful {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::feel_hypocrite(session.locale).into(),
            });
            let n = if hero.alignment_record()? > 5 {
                -5
            } else {
                -(rng.sample(WandDraw::SignedDie(5))? as i32)
            };
            hero.adjust_alignment(n, limit)?;
            if !session.hero_blind {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::engraving_fades(session.locale).into(),
                });
            }
            geography.erase_engraving(player.coord)?;
        }
    }
    if !target.is_peaceful || target.is_tame {
        return Ok(());
    }
    actors.make_hostile(target_id)?;
    let priest = session
        .ruleset
        .monster_for_actor(&target)
        .is_some_and(|a| a.id == Some(MonsterSpeciesId::ALIGNED_CLERIC));
    let delta = if priest {
        if target.alignment == player.alignment {
            -5
        } else {
            2
        }
    } else {
        -1
    };
    hero.adjust_alignment(delta, limit)?;
    let spotted = !session.unspotted.contains(&target_id);
    let sees = !session.hero_blind; // not modelled: Hallucination (session)
    let who = crate::monnam::view_of(session.ruleset, &target, spotted, sees);
    let who = nethacked_i18n::monnam::mon_nam(&who, session.locale);
    events.push(GameEvent::LogMessage {
        text: nethacked_i18n::Messages::gets_angry(&who, session.locale),
    });
    let quest = nethacked_core::get_role_quest_config_or_default(hero.role_name()?);
    if target.name.eq_ignore_ascii_case(quest.leader_name) {
        let mut got_mad = 0u32;
        for id in actors.guardians(quest.guardian_name, false, session.ruleset)? {
            if actors.actor(id)?.is_some_and(|mon| mon.is_peaceful) {
                actors.make_hostile(id)?;
                got_mad += 1;
            }
        }
        if got_mad > 0 {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::guardians_angry_too(
                    quest.guardian_name,
                    got_mad > 1,
                    session.locale,
                ),
            });
        }
    }
    Ok(())
}
