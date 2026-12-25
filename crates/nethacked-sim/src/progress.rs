//! Hero attributes and experience, ported from C `attrib.c` (`init_attr`,
//! `poisoned`; the rest is in `attributes.rs`) and `exper.c` (`experience`,
//! `newuexp`; levels are in `experience.rs`), over the role/race tables
//! extracted from `src/role.c`.

use std::collections::BTreeSet;

use nethacked_arena::ActorRecord;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::roles::{race_stats, role_stats, RaceStats, RoleStats};
use nethacked_data::MonsterSpeciesId;
use nethacked_types::{AttackType, DamageType};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

mod poison;

/// C `A_STR` .. `A_CHA` indices.
pub const A_STR: usize = 0;
pub const A_INT: usize = 1;
pub const A_WIS: usize = 2;
pub const A_DEX: usize = 3;
pub const A_CON: usize = 4;
pub const A_CHA: usize = 5;

/// The hero's attributes and experience bookkeeping (C `u.acurr`/`u.amax`,
/// `u.uexp`, `u.uhpinc[]`, `u.ueninc[]`, `u.aexe[]`, `go.oldcap`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroProgress {
    /// `ABASE()`: Str, Int, Wis, Dex, Con, Cha (Str 18/xx is 18+xx).
    pub attr_base: [i32; 6],
    /// `AMAX()`.
    pub attr_max: [i32; 6],
    /// `u.uexp`.
    pub exp: u64,
    /// `u.uhpinc[lev]`: HP gained when reaching level `lev + 1`.
    pub hp_increments: Vec<i32>,
    /// `u.ueninc[lev]`.
    pub en_increments: Vec<i32>,
    /// `u.ulevelmax`.
    pub level_max: u32,
    /// C `u.aexe[]` (`AEXE()`, `schar`, you.h/attrib.h): per-attribute
    /// exercise counters indexed by [`A_STR`]..[`A_CHA`], initially 0.
    /// Old saves load as all zero. Omitted from saves while all zero, so
    /// pre-HE02 rows re-encode byte-identically (exact owner codec).
    #[serde(default, skip_serializing_if = "is_unexercised")]
    pub attr_exercise: [i8; 6],
    /// C `go.oldcap` (decl.h:741, `0` at decl.c:606): the encumbrance tier
    /// last reported by `encumber_msg` (pickup.c:1978-2019). Only the HE02
    /// exercise seam updates it. Old saves load as unencumbered. Omitted from
    /// saves while unencumbered, as above.
    #[serde(default = "unencumbered", skip_serializing_if = "is_unencumbered")]
    pub last_reported_encumbrance: EncumbranceTier,
    /// C `u.urexp`, the score so far (`crate::end::more_experienced`).
    #[serde(default)]
    pub urexp: i64,
    /// C `u.abon` (`ABON()`): worn ring and armour bonuses (M3 sets them).
    #[serde(default, skip_serializing_if = "crate::attributes::all_zero")]
    pub abon: [i32; 6],
    /// C `u.atemp` (`ATEMP()`): temporary losses (hunger Str, wounded legs Dex).
    #[serde(default, skip_serializing_if = "crate::attributes::all_zero")]
    pub atemp: [i32; 6],
    /// C `u.atime` (`ATIME()`): turns until an `atemp` steps back.
    #[serde(default, skip_serializing_if = "crate::attributes::all_zero")]
    pub atime: [i32; 6],
    /// C `svc.context.next_attrib_check`, the turn of the next `exerchk` test.
    #[serde(default = "crate::attributes::first_attrib_check")]
    pub next_attrib_check: u64,
    /// C `u.uspellprot`, the protection spell's AC bonus;
    /// `find_ac` and `magic_negation` read it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub uspellprot: u32,
    /// C `u.uhitinc`: the rings of increase accuracy's to-hit bonus
    /// (`Ring_on`). Read by `find_roll_to_hit` (melee) and `thitmonst`
    /// (missiles). Not modelled: enlightenment's line
    /// (`attributes_enlightenment`, unassigned).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub uhitinc: i32,
    /// C `u.udaminc`: the rings of increase damage's bonus (`Ring_on`).
    /// Read by `hmon_hitmon_dmg_recalc` (melee and missile hits) and
    /// `toss_up`. Not modelled readers: a polymorphed hero's kick, claw,
    /// touch and hug (`mhitm_ad_phys`, M5-15; `hmonas`, M7-54); kicking a
    /// monster (`kickdmg`, U-33); digging (`dig`, U-34); enlightenment's line
    /// (`attributes_enlightenment`, unassigned).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub udaminc: i32,
    /// C `pickup_prev` of the `$` stack, which is the number
    /// [`SimulationWorld::player_gold`] here: she just picked gold up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub purse_picked: bool,
    /// C `gw.wailmsg`: the turn she was last told that she is near death.
    #[serde(default, skip_serializing_if = "never")]
    pub wailmsg: u64,
    /// C `u.ulevelpeak`: really the highest level reached; it never goes down.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_peak: u32,
    /// C `u.ucleansed`: the turn a priest last cleansed her.
    #[serde(default, skip_serializing_if = "never")]
    pub ucleansed: u64,
    /// C `svm.mvitals[].photographed`: the kinds she has photographed.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub photographed: BTreeSet<MonsterSpeciesId>,
}

fn never(turn: &u64) -> bool {
    *turn == 0
}

fn is_zero_i32(n: &i32) -> bool {
    *n == 0
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// C `go.oldcap` initial value (decl.c:606): `UNENCUMBERED`.
fn unencumbered() -> EncumbranceTier {
    EncumbranceTier::Unencumbered
}

/// Serde skip predicate: the `go.oldcap` initial value.
fn is_unencumbered(tier: &EncumbranceTier) -> bool {
    *tier == unencumbered()
}

/// Serde skip predicate: no attribute has been exercised.
fn is_unexercised(aexe: &[i8; 6]) -> bool {
    *aexe == [0; 6]
}

impl Default for HeroProgress {
    fn default() -> Self {
        Self {
            attr_base: [0; 6],
            attr_max: [0; 6],
            exp: 0,
            hp_increments: Vec::new(),
            en_increments: Vec::new(),
            level_max: 0,
            attr_exercise: [0; 6],
            last_reported_encumbrance: unencumbered(),
            urexp: 0,
            abon: [0; 6],
            atemp: [0; 6],
            atime: [0; 6],
            next_attrib_check: crate::attributes::first_attrib_check(),
            uspellprot: 0,
            uhitinc: 0,
            udaminc: 0,
            purse_picked: false,
            wailmsg: 0,
            level_peak: 0,
            ucleansed: 0,
            photographed: BTreeSet::new(),
        }
    }
}

/// C `newuexp()` (exper.c:14): experience needed for level `lev + 1`.
pub fn newuexp(lev: u32) -> u64 {
    match lev {
        0 => 0,
        1..=9 => 10 * (1u64 << lev),
        10..=19 => 10_000 * (1u64 << (lev - 10)),
        _ => 10_000_000 * u64::from(lev - 19),
    }
}

/// C `experience()` (exper.c:85-160) for killing a monster: `m_lev`, AC,
/// speed and attacks from the monster's data. The eel-drowning bonus reads
/// the hero (`Amphibious`) and is added by the caller; revived/cloned
/// discounts are not modelled.
pub fn experience(
    level: u32,
    ac: i32,
    speed: u32,
    attacks: &[nethacked_types::Attack],
    nasty: bool,
    mail_daemon: bool,
) -> u64 {
    let lev = level as i64;
    let mut tmp: i64 = 1 + lev * lev;
    if ac < 3 {
        tmp += i64::from(7 - ac) * if ac < 0 { 2 } else { 1 };
    }
    if speed > 12 {
        tmp += if speed > 18 { 5 } else { 3 };
    }
    for a in attacks {
        // C: aatyp > AT_BUTT (AT_NONE..AT_BUTT are 0..4)
        let weak = matches!(
            a.at,
            AttackType::Passive
                | AttackType::Claw
                | AttackType::Bite
                | AttackType::Kick
                | AttackType::Butt
        );
        if !weak {
            tmp += match a.at {
                AttackType::Weapon => 5,
                AttackType::Magic => 10,
                _ => 3,
            };
        }
    }
    for a in attacks {
        // C: AD_PHYS < adtyp < AD_BLND (MAGM, FIRE, COLD, SLEE, DISN, ELEC, DRST, ACID)
        let elemental = matches!(
            a.ad,
            DamageType::MagicMissile
                | DamageType::Fire
                | DamageType::Cold
                | DamageType::Sleep
                | DamageType::Disintegrate
                | DamageType::Elec
                | DamageType::DrainStr
                | DamageType::Acid
        );
        if elemental {
            tmp += 2 * lev;
        } else if matches!(
            a.ad,
            DamageType::DrainLife | DamageType::Stone | DamageType::Slime
        ) {
            tmp += 50;
        } else if a.ad != DamageType::Phys {
            tmp += lev;
        }
        if i64::from(a.d) * i64::from(a.n) > 23 {
            tmp += lev;
        }
    }
    if nasty {
        tmp += 7 * lev;
    }
    if level > 8 {
        tmp += 50;
    }
    if mail_daemon {
        tmp = 1;
    }
    tmp.max(0) as u64
}

impl SimulationWorld {
    pub(crate) fn stats(&self) -> (&'static RoleStats, &'static RaceStats) {
        let role = role_stats(self.role_name())
            .or_else(|| role_stats("valkyrie"))
            .expect("C role table");
        (role, race_stats(self.hero_race))
    }

    pub(crate) fn hero_level(&self) -> u32 {
        self.arena.actors.get(self.player_id).map_or(1, |p| p.level)
    }

    /// C `init_attr(75)` (attrib.c): role minimums, then the remaining points
    /// distributed by the role's weights up to the race maximum.
    pub(crate) fn init_hero_attributes(&mut self) {
        let (role, race) = self.stats();
        let mut np: i32 = 75;
        let mut base = role.attr_base;
        np -= base.iter().sum::<i32>();
        let mut tries = 0;
        while np > 0 && tries < 100 {
            let mut x = self.rn2(100) as i32;
            let mut i = 0;
            while i < 6 {
                x -= role.attr_dist[i];
                if x < 0 {
                    break;
                }
                i += 1;
            }
            if i >= 6 {
                continue;
            }
            if base[i] >= race.attr_max[i] {
                tries += 1;
                continue;
            }
            tries = 0;
            base[i] += 1;
            np -= 1;
        }
        self.progress.attr_base = base;
        self.progress.attr_max = base;
        self.progress.level_max = self.hero_level();
    }

    /// C `AEXE(i)` (attrib.h): the hero's exercise counter for attribute `i`
    /// ([`A_STR`]..[`A_CHA`]).
    ///
    /// # Panics
    ///
    /// Panics if `i >= 6` (indexes like [`Self::hero_attr`]).
    pub fn hero_exercise_counter(&self, i: usize) -> i8 {
        self.progress.attr_exercise[i]
    }

    /// Experience for the hero killing `victim` (C `xkilled` -> `experience`),
    /// of whose species `nk` have died.
    pub(crate) fn award_kill_experience(
        &mut self,
        victim: &ActorRecord,
        nk: u32,
        events: &mut Vec<GameEvent>,
    ) {
        if self.ruleset.monster_for_actor(victim).is_none() {
            return;
        }
        let tmp = self.experience_of(victim, nk);
        crate::end::more_experienced(&mut self.progress, tmp, 0);
        self.newexplevel(events); // will decide if you go up
    }

    /// C `experience(mtmp, nk)`: what the hero learns from `victim`, of
    /// whose kind she has killed `nk`.
    // C: exper.c experience
    pub(crate) fn experience_of(&self, victim: &ActorRecord, nk: u32) -> u64 {
        let Some(def) = self.ruleset.monster_for_actor(victim) else {
            return 0;
        };
        let exp = experience(
            victim.level,
            victim.ac,
            def.speed,
            &def.attacks,
            nethacked_data::mondata::extra_nasty(def),
            def.id == Some(nethacked_data::MonsterSpeciesId::MAIL_DAEMON),
        );
        // C exper.c experience: `tmp2 == AD_WRAP && ptr->mlet == S_EEL &&
        // !Amphibious` adds 1000 per such attack (additive, as the revived
        // discount it would precede is not modelled).
        let wraps = def.attacks.iter().filter(|a| a.ad == DamageType::Wrap);
        let eel = def.glyph == ';' && !self.hero_amphibious();
        let bonus = if eel { 1000 * wraps.count() as u64 } else { 0 };
        let mut tmp = exp + bonus;
        if victim.mon.mrevived || victim.mon.mcloned {
            tmp = repeated_kill(tmp, nk);
        }
        tmp
    }

    /// C `Amphibious`: magical breathing from any source, or an amphibious
    /// form.
    // C: youprop.h Amphibious
    pub(crate) fn hero_amphibious(&self) -> bool {
        let magical = self.uprop(nethacked_data::Prop::MagicalBreathing);
        let breathing = magical.intrinsic != 0 || magical.extrinsic != 0;
        let form = self.hero.upolyd().then(|| self.youmonst_data()).flatten();
        breathing || form.is_some_and(nethacked_data::mondata::amphibious)
    }
}

/// C `experience`'s discount for "the same monster" killed again: half for
/// each further score of the species' dead (exper.c:143).
// C: part of exper.c experience
fn repeated_kill(mut tmp: u64, mut nk: u32) -> u64 {
    let (mut i, mut tmp2) = (0, 20);
    while nk > tmp2 && tmp > 1 {
        tmp = tmp.div_ceil(2);
        nk -= tmp2;
        if i & 1 != 0 {
            tmp2 += 20;
        }
        i += 1;
    }
    tmp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newuexp_matches_c_table() {
        assert_eq!(newuexp(0), 0);
        assert_eq!(newuexp(1), 20);
        assert_eq!(newuexp(9), 5_120);
        assert_eq!(newuexp(10), 10_000);
        assert_eq!(newuexp(19), 5_120_000);
        assert_eq!(newuexp(20), 10_000_000);
    }

    #[test]
    fn experience_for_a_newt_and_a_soldier_ant() {
        use nethacked_types::Attack;
        let bite = |ad, n, d| Attack {
            at: AttackType::Bite,
            ad,
            n,
            d,
        };
        // newt: level 0, AC 8, speed 6, bite 1d3 -> 1 + 0
        assert_eq!(
            experience(0, 8, 6, &[bite(DamageType::Phys, 1, 3)], false, false),
            1
        );
        // soldier ant: level 3, AC 3, speed 18, bite 2d4, sting 3d4 AD_DRST
        let sting = Attack {
            at: AttackType::Sting,
            ad: DamageType::DrainStr,
            n: 3,
            d: 4,
        };
        // 1+9, speed 18 > 12 -> +3, sting > AT_BUTT -> +3, DRST -> +2*3
        assert_eq!(
            experience(
                3,
                3,
                18,
                &[bite(DamageType::Phys, 2, 4), sting],
                false,
                false
            ),
            22
        );
    }

    #[test]
    fn attributes_start_from_the_c_role_tables() {
        for seed in 0..20 {
            let mut sim = SimulationWorld::new_with_seed(seed);
            sim.init_hero_attributes(); // without the variation that follows it
            let (role, race) = sim.stats();
            let a = sim.progress.attr_base;
            for i in 0..6 {
                assert!(
                    a[i] >= role.attr_base[i] && a[i] <= race.attr_max[i],
                    "{a:?}"
                );
            }
            assert_eq!(a.iter().sum::<i32>(), 75, "{a:?}");
        }
    }

    #[test]
    fn enough_experience_levels_up_and_losexp_takes_it_back() {
        let mut sim = SimulationWorld::new_with_seed(3);
        let pid = sim.player_id;
        let (hp0, lvl0) = (sim.arena.actors[pid].max_hp, sim.arena.actors[pid].level);
        let mut ev = Vec::new();
        crate::end::more_experienced(&mut sim.progress, newuexp(lvl0), 0);
        sim.newexplevel(&mut ev);
        assert_eq!(sim.arena.actors[pid].level, lvl0 + 1);
        assert!(ev.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text == &format!("Welcome to experience level {}.", lvl0 + 1))));
        let gained = sim.arena.actors[pid].max_hp - hp0;
        assert!(gained >= 1);
        let mut ev = Vec::new();
        assert!(!sim.losexp(Some("life drainage"), &mut ev));
        assert_eq!(sim.arena.actors[pid].level, lvl0);
        assert!(ev.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text == &format!("Farvel level {}.", lvl0 + 1))));
        assert_eq!(sim.arena.actors[pid].max_hp, hp0.max(lvl0.max(10)));
    }
}
