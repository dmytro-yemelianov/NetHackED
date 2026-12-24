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

/// What [`SimulationWorld::hero_exploding_wand_losehp`] did to the hero.
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoseHpOutcome {
    /// The current form kept a hit point.
    Survived,
    /// The form fell below 1 and `rehumanize` ran, which may have ended the
    /// game itself.
    Rehumanized,
    /// Unpolymorphed death (`hack.c:4282-4288`): "You die..." was emitted.
    /// Terminal for the backfire; the caller ends the game with the killer
    /// (`SimulationWorld::end_after_backfire`).
    Died {
        killer: String,
        format: KillerFormat,
    },
}

impl SimulationWorld {
    /// C `losehp(Maybe_Half_Phys(dmg), "exploding wand", KILLED_BY_AN)` from
    /// wand `backfire`, after its `d()`. `None` when the player actor record
    /// is missing.
    // C: zap.c backfire
    pub fn hero_exploding_wand_losehp(
        &mut self,
        raw_dmg: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<LoseHpOutcome> {
        let n = maybe_half_phys(raw_dmg, self.half_physical_damage());
        self.arena.actors.get(self.player_id)?;
        let was_polymorphed = self.hero.upolyd();
        if self.damage_hero(n, events) {
            say(events, nethacked_i18n::Messages::you_die(self.locale));
            return Some(LoseHpOutcome::Died {
                killer: EXPLODING_WAND_KILLER.to_owned(),
                format: KillerFormat::KilledByAn,
            });
        }
        Some(match was_polymorphed && !self.hero.upolyd() {
            true => LoseHpOutcome::Rehumanized,
            false => LoseHpOutcome::Survived,
        })
    }
}
