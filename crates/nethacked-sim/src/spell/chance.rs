//! Whether a spell is cast (C spell.c `rejectcasting`, `spelleffects_check`,
//! `percent_success`), and what a caster's gifts add to it (C zap.c).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::roles::{role_stats, RoleSpells, SpellStat};
use nethacked_data::{ItemKindId as K, Material, RoleId};
use nethacked_i18n::{CasterLine, Messages};
use nethacked_types::{Skill, SkillLevel};

use super::{spell_skilltype, KEEN};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `uarmhbon`, `uarmgbon`, `uarmfbon` (spell.c:106-108): metal on the
/// head, the hands and the feet interferes.
const METAL_PENALTY: [(ArmorSlot, i32); 3] = [
    (ArmorSlot::Helmet, 4),
    (ArmorSlot::Gloves, 6),
    (ArmorSlot::Boots, 2),
];

/// C `SPELL_LEV_PW(lvl)` (spell.h:36).
pub(crate) const fn spell_lev_pw(lvl: u32) -> u32 {
    lvl * 5
}

/// C `isqrt(val)`: the whole part of the square root.
// C: hacklib.c isqrt
fn isqrt(val: i32) -> i32 {
    val.max(0).isqrt()
}

/// The spells of `urole.spelheal`, the role's emergency bonus.
const EMERGENCY: [K; 6] = [
    K::SPE_HEALING,
    K::SPE_EXTRA_HEALING,
    K::SPE_CURE_BLINDNESS,
    K::SPE_CURE_SICKNESS,
    K::SPE_RESTORE_ABILITY,
    K::SPE_REMOVE_CURSE,
];

impl SimulationWorld {
    /// C `num_spells()`: the spells in her book.
    // C: spell.c num_spells
    pub(crate) fn num_spells(&self) -> i32 {
        self.spells.spl_book.len() as i32
    }

    /// The spell numbers of C's `urole`.
    pub(crate) fn role_spells(&self) -> RoleSpells {
        match self.role_id.and_then(|r| self.ruleset.role(r)) {
            Some(role) => role.spells,
            None => role_stats(&self.role_name).map_or_else(RoleSpells::default, |r| r.spells),
        }
    }

    /// C `P_SKILL(spell_skilltype(otyp))`.
    pub(crate) fn spell_skill(&self, otyp: K) -> SkillLevel {
        let skill: Option<Skill> = spell_skilltype(otyp);
        skill.map_or(SkillLevel::Restricted, |s| self.hero.skills.level(s))
    }

    /// C `rejectcasting()`: some of what keeps her from casting any spell.
    // C: spell.c rejectcasting
    pub(super) fn rejectcasting(&self, events: &mut Vec<GameEvent>) -> bool {
        let why = self.casting_refused();
        if let Some(why) = why {
            say(events, Messages::caster_line(why, self.locale));
        }
        why.is_some()
    }

    /// Why `rejectcasting` would refuse, before any spell is picked.
    // C: part of spell.c rejectcasting
    pub fn casting_refused(&self) -> Option<CasterLine> {
        let staff = self.uwep().and_then(|w| self.otyp(w)) == Some(K::QUARTERSTAFF);
        if self.stunned() {
            Some(CasterLine::Stunned)
        } else if !self.can_chant() {
            Some(CasterLine::NoChant)
        } else if !self.freehand() && !staff {
            Some(CasterLine::ArmsNotFree)
        } else {
            None
        }
    }

    /// C `spelleffects_check(spell, &res, &energy)` of entry `spell` of her
    /// book: the energy it takes, or the result of a cast that ends here.
    // C: spell.c spelleffects_check
    pub(super) fn spelleffects_check(
        &mut self,
        spell: Option<usize>,
        events: &mut Vec<GameEvent>,
    ) -> Result<u32, i32> {
        let confused = self.confusion();
        let Some(spell) = spell else {
            return Err(0);
        };
        if self.rejectcasting(events) {
            return Err(0); // no time elapses
        }
        let entry = self.spells.spl_book[spell].clone();
        let energy = spell_lev_pw(entry.sp_lev); // 5 <= energy <= 35
        if self.memory_fails(spell, energy, events) {
            return Err(1);
        }
        self.too_weak_to_cast(entry.sp_id, events)?;
        let res = self.pay_amulet(energy, events);
        if energy > self.player_pw {
            let what = if self.player_pw < self.player_max_pw {
                CasterLine::NoEnergy // not at full energy => normal message
            } else if energy as i32 > self.plight.uenpeak {
                CasterLine::NoEnergyYet // haven't ever had enough
            } else {
                CasterLine::NoEnergyAnymore // once had enough but have lost some since
            };
            say(events, Messages::caster_line(what, self.locale));
            return Err(res);
        }
        if entry.sp_id != K::SPE_DETECT_FOOD {
            self.cast_hunger(energy as i32, events);
        }
        let chance = self.percent_success(spell);
        if confused || self.rnd(100) as i32 > chance {
            say(
                events,
                Messages::caster_line(CasterLine::Fails, self.locale),
            );
            self.player_pw -= energy / 2;
            return Err(1);
        }
        Ok(energy)
    }

    /// The memory of entry `spell`: whether it is gone and the cast turns
    /// against her; the warnings of one that fades.
    // C: part of spell.c spelleffects_check
    fn memory_fails(&mut self, spell: usize, energy: u32, events: &mut Vec<GameEvent>) -> bool {
        let know = self.spells.spl_book[spell].sp_know;
        let line = if know <= 0 {
            say(
                events,
                Messages::caster_line(CasterLine::Twisted, self.locale),
            );
            CasterLine::Nightmares
        } else if know <= KEEN / 200 {
            CasterLine::Strain // 100 turns left
        } else if know <= KEEN / 40 {
            CasterLine::Difficulty // 500 turns left
        } else if know <= KEEN / 20 {
            CasterLine::Faint // 1000 turns left
        } else if know <= KEEN / 10 {
            CasterLine::Fading // 2000 turns left
        } else {
            return false;
        };
        say(events, Messages::caster_line(line, self.locale));
        if know > 0 {
            return false;
        }
        self.spell_backfire(spell, events);
        let lost = self.rnd(energy);
        self.player_pw = self.player_pw.saturating_sub(lost);
        true
    }

    /// Hunger, weakness or a load that keeps her from casting `otyp`.
    // C: part of spell.c spelleffects_check
    fn too_weak_to_cast(&mut self, otyp: K, events: &mut Vec<GameEvent>) -> Result<(), i32> {
        let line = if self.player_nutrition <= 10 && otyp != K::SPE_DETECT_FOOD {
            CasterLine::Hungry
        } else if self.acurr(Attr::Str) < 4 && otyp != K::SPE_RESTORE_ABILITY {
            CasterLine::Weak
        } else {
            let line = Messages::concentration_falters(self.locale);
            return match self.check_capacity_saying(line, events) {
                true => Err(1),
                false => Ok(()),
            };
        };
        say(events, Messages::caster_line(line, self.locale));
        Err(0)
    }

    /// The Amulet's share of a spell she could pay for; time is used even if
    /// the spell doesn't get cast.
    // C: part of spell.c spelleffects_check
    fn pay_amulet(&mut self, energy: u32, events: &mut Vec<GameEvent>) -> i32 {
        if !self.hero_has_amulet() || self.player_pw < energy {
            return 0;
        }
        let line = Messages::amulet_drains(self.you_feel(), self.locale);
        say(events, &line);
        let drained = self.rnd(2 * energy);
        self.player_pw = self.player_pw.saturating_sub(drained);
        1
    }

    /// Casting makes her hungry; a Wizard's Intelligence spares her.
    // C: part of spell.c spelleffects_check
    fn cast_hunger(&mut self, energy: i32, events: &mut Vec<GameEvent>) {
        let mut hungr = energy * 2;
        let intell = match self.role_is(RoleId::Wizard) {
            true => self.acurr(Attr::Int),
            false => 10,
        };
        match intell {
            17..=25 => hungr = 0,
            16 => hungr /= 4,
            15 => hungr /= 2,
            _ => {}
        }
        // don't put player (quite) into fainting from casting a spell
        let hungr = hungr.min(self.player_nutrition - 3);
        self.more_hungry(hungr, events);
    }

    /// C `spell_backfire(spell)`: a forgotten spell disorients her.
    // C: spell.c spell_backfire
    fn spell_backfire(&mut self, spell: usize, events: &mut Vec<GameEvent>) {
        let duration = (self.spells.spl_book[spell].sp_lev + 1) * 3; // 6..24
        let old = &self.hero.afflictions.transient;
        let (old_stun, old_conf) = (old.stunned, old.confused);
        match self.rn2(10) {
            0..=3 => self.make_confused(old_conf + duration, false, events), // 40%
            4..=6 => {
                self.make_confused(old_conf + 2 * duration / 3, false, events); // 30%
                self.make_stunned(old_stun + duration / 3, false, events);
            }
            7 | 8 => {
                self.make_stunned(old_stun + 2 * duration / 3, false, events); // 20%
                self.make_confused(old_conf + duration / 3, false, events);
            }
            _ => self.make_stunned(old_stun + duration, false, events), // 10%
        }
    }

    /// The percent of casts of entry `spell` that fail, as the spell menu shows it; what keeps
    /// her from casting at all is not in it. The handbook's calculator asks this.
    // C: spell.c dospellmenu
    pub fn spell_failure(&self, spell: usize) -> i32 {
        100 - self.percent_success(spell)
    }

    /// C `percent_success(spell)`: how likely she casts entry `spell`.
    // C: spell.c percent_success
    pub(crate) fn percent_success(&self, spell: usize) -> i32 {
        let entry = &self.spells.spl_book[spell];
        let (otyp, lev) = (entry.sp_id, entry.sp_lev as i32);
        let spelspec = self.role_spells().spelspec == Some(otyp);
        let splcaster = self.splcaster(otyp);

        // the caster's `magic' statistic, then her level and her skill
        let statused = match self.role_spells().spelstat {
            SpellStat::Int => self.acurr(Attr::Int),
            SpellStat::Wis => self.acurr(Attr::Wis),
        };
        let mut chance = 11 * statused / 2;
        let skill = self.spell_skill(otyp).max(SkillLevel::Unskilled) as i32 - 1;
        let difficulty = (lev - 1) * 4 - ((skill * 6) + (self.hero_level() as i32 / 3) + 1);
        if difficulty > 0 {
            // Player is too low level or unskilled.
            chance -= isqrt(900 * difficulty + 2000);
        } else {
            // the law of diminishing returns sets in quickly
            chance += (15 * -difficulty / lev).min(20);
        }
        chance = chance.clamp(0, 120);

        // Wearing anything but a light shield makes it very awkward
        let uarms = self.worn_in(ArmorSlot::Shield);
        let light = self.ruleset.item_by_id(K::SMALL_SHIELD);
        let light = light.map_or(0, |d| crate::obj_classes::weight(d) as u32);
        if uarms.is_some_and(|s| self.weight(s) > light) {
            chance /= if spelspec { 2 } else { 4 };
        }
        chance = chance * (20 - splcaster) / 15 - splcaster;
        chance.clamp(0, 100)
    }

    /// `percent_success`'s `splcaster`: the role, its own spells, and the
    /// armor that hinders her; 20 at most, the worst.
    // C: part of spell.c percent_success
    fn splcaster(&self, otyp: K) -> i32 {
        let urole = self.role_spells();
        let worn = |slot| self.worn_in(slot);
        let metal = |obj: Option<ItemId>| obj.is_some_and(|o| self.is_metallic(o));
        let robe = worn(ArmorSlot::Cloak).and_then(|c| self.otyp(c)) == Some(K::ROBE);
        // Knights don't get metal armor penalty for clerical spells
        let cleric = spell_skilltype(otyp) == Some(Skill::ClericSpell);
        let paladin_bonus = self.role_is(RoleId::Knight) && cleric;

        let mut splcaster = urole.spelbase;
        if metal(worn(ArmorSlot::Suit)) && !paladin_bonus {
            splcaster += if robe {
                urole.spelarmr / 2
            } else {
                urole.spelarmr
            };
        } else if robe {
            splcaster -= urole.spelarmr;
        }
        if worn(ArmorSlot::Shield).is_some() {
            splcaster += urole.spelshld;
        }
        if self.uwep().and_then(|w| self.otyp(w)) == Some(K::QUARTERSTAFF) {
            splcaster -= 3; // Small bonus
        }
        if !paladin_bonus {
            for (slot, penalty) in METAL_PENALTY {
                if metal(worn(slot)) {
                    splcaster += penalty;
                }
            }
        }
        if urole.spelspec == Some(otyp) {
            splcaster += urole.spelsbon;
        }
        if EMERGENCY.contains(&otyp) {
            splcaster += urole.spelheal;
        }
        splcaster.min(20)
    }

    /// C `is_metallic(obj)`: iron to mithril.
    // C: objclass.h is_metallic
    fn is_metallic(&self, obj: ItemId) -> bool {
        let of = self.otyp(obj).map(|k| self.oc_material(k));
        of.is_some_and(|m| (Material::Iron..=Material::Mithril).contains(&m))
    }

    /// C `spell_damage_bonus(dmg)`: her Intelligence, and her level.
    // C: zap.c spell_damage_bonus
    pub(crate) fn spell_damage_bonus(&self, dmg: i32) -> i32 {
        let (intell, ulevel) = (self.acurr(Attr::Int), self.hero_level());
        // Punish low intelligence before low level else low intelligence
        // gets punished only when high level
        if intell <= 9 {
            // -3 penalty, but never reduce combined amount below 1
            match dmg {
                ..=1 => dmg,
                2..=3 => 1,
                _ => dmg - 3,
            }
        } else if intell <= 13 || ulevel < 5 {
            dmg
        } else if intell <= 18 {
            dmg + 1
        } else if intell <= 24 || ulevel < 14 {
            dmg + 2
        } else {
            dmg + 3 // Int 25
        }
    }

    /// C `spell_hit_bonus(skill)`: her skill in the class of the spell
    /// `otyp`, and her Dexterity.
    // C: zap.c spell_hit_bonus
    pub(crate) fn spell_hit_bonus(&self, otyp: K) -> i32 {
        let hit_bon = match self.spell_skill(otyp) {
            SkillLevel::Restricted | SkillLevel::Unskilled => -4,
            SkillLevel::Skilled => 2,
            SkillLevel::Expert => 3,
            _ => 0,
        };
        let dex = self.acurr(Attr::Dex);
        hit_bon
            + match dex {
                ..=3 => -3,
                4 | 5 => -2,
                6 | 7 => -1,
                8..=13 => 0,
                _ => dex - 14, // Even increment for dexterous heroes
            }
    }
}
