//! `losehp` of an exploding wand, and `Maybe_Half_Phys`.

use super::*;

/// C `Maybe_Half_Phys(dmg)` (`hack.h:1236-1237`): `half ? (dmg+1)/2 : dmg`,
/// truncating division as in C; for `dmg >= 1` this is `ceil(dmg/2) >= 1`.
pub fn maybe_half_phys(dmg: i32, half: bool) -> i32 {
    if half {
        (dmg + 1) / 2
    } else {
        dmg
    }
}

/// C `svk.killer.format` values (`hack.h:602-604`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KillerFormat {
    /// `KILLED_BY_AN`
    KilledByAn,
    /// `KILLED_BY`
    KilledBy,
    /// `NO_KILLER_PREFIX`
    NoKillerPrefix,
}

/// C `backfire` killer name (`zap.c:2612`).
pub const EXPLODING_WAND_KILLER: &str = "exploding wand";

/// C `recharge` killer name (`read.c:814`).
pub const EXPLODING_RING_KILLER: &str = "exploding ring";

/// Typed result of [`exploding_wand_losehp`], derived from the pre-damage
/// polymorph state and [`nethacked_core::polymorph::PolyDamageResult`].
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoseHpOutcome {
    /// Current form kept HP >= 1 (`BaseDamaged` unpolymorphed, `Absorbed` polymorphed).
    Survived,
    /// Polymorphed form fell below 1 HP and the hero reverted with base HP
    /// untouched (`rehumanize` -> `polyman`, `polyself.c:1367-1418`).
    Rehumanized,
    /// Unpolymorphed death (`hack.c:4282-4288`): "You die..." was emitted.
    /// Terminal for the backfire; the caller ends the game with the killer
    /// (`SimulationWorld::end_after_backfire`).
    Died {
        killer: String,
        format: KillerFormat,
    },
    /// HELD to HE07-zap-rehumanize: polymorphed hero whose revert left base HP
    /// below 1 (unhealthy-form edge). Actor state matches `damage_hero`'s death
    /// (hp 0, `is_dead`); no "You die...", no unhealthy-form text, no killer.
    HeldUnhealthyForm,
}

/// C `losehp(Maybe_Half_Phys(dmg), "exploding wand", KILLED_BY_AN)` from wand
/// `backfire` (`zap.c:2612`, after the `d()` draw at `zap.c:2611`;
/// `hack.c:4256-4291`). Applies [`maybe_half_phys`]
/// once, then mirrors `damage_hero`'s sync/`apply_poly_damage`/write-back
/// (combat.rs, duplicated per ruling R4; drift is caught by the in-crate
/// differential test). Consumes no RNG and no time. `locale` only selects the
/// existing revert-form text; "You die..." is English in every locale.
pub fn exploding_wand_losehp(
    hero: &mut nethacked_types::Hero,
    actor: &mut nethacked_arena::ActorRecord,
    raw_dmg: i32,
    half: bool,
    locale: nethacked_types::Locale,
    events: &mut Vec<GameEvent>,
) -> LoseHpOutcome {
    use nethacked_core::polymorph::{apply_poly_damage, PolyDamageResult};
    let n = maybe_half_phys(raw_dmg, half);
    let was_polymorphed = hero.polymorph.is_some();
    SimulationWorld::sync_hero_form_from_actor(hero, actor);
    // Unchanging is not tracked on Hero; `false` also keeps the revert path.
    match apply_poly_damage(hero, n, false) {
        PolyDamageResult::Absorbed | PolyDamageResult::BaseDamaged => {
            if let Some(poly) = &hero.polymorph {
                actor.hp = poly.hp.max(0) as u32;
                actor.max_hp = poly.max_hp.max(0) as u32;
            } else {
                actor.hp = hero.base_hp.max(0) as u32;
                actor.max_hp = hero.base_max_hp.max(0) as u32;
            }
            LoseHpOutcome::Survived
        }
        PolyDamageResult::Reverted => {
            actor.hp = hero.base_hp.max(0) as u32;
            actor.max_hp = hero.base_max_hp.max(0) as u32;
            say(events, nethacked_i18n::Messages::revert_form(locale));
            LoseHpOutcome::Rehumanized
        }
        PolyDamageResult::Dead => {
            actor.hp = 0;
            actor.is_dead = true;
            if was_polymorphed {
                LoseHpOutcome::HeldUnhealthyForm
            } else {
                say(events, "You die...");
                LoseHpOutcome::Died {
                    killer: EXPLODING_WAND_KILLER.to_owned(),
                    format: KillerFormat::KilledByAn,
                }
            }
        }
    }
}

impl SimulationWorld {
    /// [`exploding_wand_losehp`] on the hero and player actor, with `half`
    /// read from [`Self::half_physical_damage`] at the call. `None`
    /// when the player actor record is missing.
    pub fn hero_exploding_wand_losehp(
        &mut self,
        raw_dmg: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<LoseHpOutcome> {
        let half = self.half_physical_damage();
        let locale = self.locale;
        let actor = self.arena.actors.get_mut(self.player_id)?;
        Some(exploding_wand_losehp(
            &mut self.hero,
            actor,
            raw_dmg,
            half,
            locale,
            events,
        ))
    }
}
