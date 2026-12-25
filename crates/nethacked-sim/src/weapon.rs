//! The object terms of a hit (C `weapon.c` `hitval`, `dmgval`,
//! `weapon_type`) and the object predicates of `obj.h` they read.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::hates_light;
use nethacked_data::{
    item_skill_id, ItemKindId as K, Material, MonsterDef, MonsterSize, MonsterSpeciesId,
};
use nethacked_types::{Buc, Coord, ItemClass, Skill};

use crate::actions::equipment::resolve_item_def;
use crate::monmove::resist::vampshifter;
use crate::potion::hates_blessings;
use crate::world::SimulationWorld;

/// What C's weapon code reads of an object (`otmp`, `objects[otmp->otyp]`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WeaponObj {
    pub(crate) id: ItemId,
    pub(crate) otyp: Option<K>,
    pub(crate) class: ItemClass,
    /// C `oc_skill`: the skill, and whether C negates it (ammunition and
    /// missiles); `None` is `P_NONE`.
    pub(crate) skill: Option<(Skill, bool)>,
    pub(crate) spe: i32,
    pub(crate) blessed: bool,
    /// C `greatest_erosion` (the engine keeps one erosion).
    pub(crate) erosion: i32,
    /// C `oc_wsdam`, `oc_wldam`.
    pub(crate) sdam: u32,
    pub(crate) ldam: u32,
    /// C `owt`.
    pub(crate) owt: u32,
    /// C `oartifact`, as the `ART_*` name.
    pub(crate) artifact: Option<String>,
    /// C `objects[otyp].oc_hitbon`.
    pub(crate) hitbon: i32,
    /// C `objects[otyp].oc_material`.
    pub(crate) material: Material,
    /// C `bimanual(otmp)`.
    pub(crate) bimanual: bool,
    /// C `quan`.
    pub(crate) quan: u32,
    /// C `artifact_light(otmp) && otmp->lamplit`.
    pub(crate) lit: bool,
}

/// What C's weapon code reads of the target (`mon`, `mon->data`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Target {
    pub(crate) id: ActorId,
    pub(crate) species: Option<MonsterSpeciesId>,
    /// C `bigmonst`.
    pub(crate) big: bool,
    /// C `mlet`, as the class symbol.
    pub(crate) mlet: char,
    /// C `mon_hates_blessings`: undead, a demon, or a vampire in another form.
    pub(crate) hates_blessings: bool,
    pub(crate) swimmer: bool,
    pub(crate) passes_walls: bool,
    pub(crate) thick_skinned: bool,
    /// C `mon_hates_silver`.
    pub(crate) hates_silver: bool,
    /// C `hates_light`.
    pub(crate) hates_light: bool,
    /// C `mon->data == &mons[PM_SHADE]`.
    pub(crate) shade: bool,
    pub(crate) at: Coord,
}

/// C `is_ammo`: arrows, bolts, sling stones.
pub(crate) fn is_ammo(class: ItemClass, skill: Option<(Skill, bool)>) -> bool {
    matches!(class, ItemClass::Weapon | ItemClass::Gem)
        && matches!(
            skill,
            Some((Skill::Bow | Skill::Sling | Skill::Crossbow, true))
        )
}

/// C `is_missile`: darts, shuriken, boomerangs.
pub(crate) fn is_missile(class: ItemClass, skill: Option<(Skill, bool)>) -> bool {
    matches!(class, ItemClass::Weapon | ItemClass::Tool)
        && matches!(
            skill,
            Some((Skill::Dart | Skill::Shuriken | Skill::Boomerang, true))
        )
}

/// C `is_launcher`: bows, slings, crossbows.
pub(crate) fn is_launcher(class: ItemClass, skill: Option<(Skill, bool)>) -> bool {
    class == ItemClass::Weapon
        && matches!(
            skill,
            Some((Skill::Bow | Skill::Sling | Skill::Crossbow, false))
        )
}

/// C `is_weptool`: a tool with a skill.
pub(crate) fn is_weptool(class: ItemClass, skill: Option<(Skill, bool)>) -> bool {
    class == ItemClass::Tool && skill.is_some()
}

/// A weapon or tool whose `oc_skill` is `skill` (C `is_axe`, `is_pick`).
pub(crate) fn weapon_or_tool_of(obj: &WeaponObj, skill: Skill) -> bool {
    matches!(obj.class, ItemClass::Weapon | ItemClass::Tool) && obj.skill == Some((skill, false))
}

/// C `is_pole`: polearms, lances and Snickersnee.
pub(crate) fn is_pole(obj: &WeaponObj) -> bool {
    weapon_or_tool_of(obj, Skill::Polearms)
        || weapon_or_tool_of(obj, Skill::Lance)
        || obj.artifact.as_deref() == Some("ART_SNICKERSNEE")
}

/// What `dmgval` adds to the object's own die: `n` dice of `d` sides and `plus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraDice {
    pub n: u32,
    pub d: u32,
    pub plus: i32,
}

/// The extra dice of C `dmgval`'s two switches: `large` is its `bigmonst`.
// C: weapon.c dmgval
pub fn dmgval_extra(otyp: K, large: bool) -> Option<ExtraDice> {
    let dice = |n, d| Some(ExtraDice { n, d, plus: 0 });
    let one = Some(ExtraDice {
        n: 0,
        d: 0,
        plus: 1,
    });
    if large {
        match otyp {
            K::IRON_CHAIN
            | K::CROSSBOW_BOLT
            | K::MORNING_STAR
            | K::PARTISAN
            | K::RUNESWORD
            | K::ELVEN_BROADSWORD
            | K::BROADSWORD => one,
            K::FLAIL | K::RANSEUR | K::VOULGE => dice(1, 4),
            K::ACID_VENOM | K::HALBERD | K::SPETUM => dice(1, 6),
            K::BATTLE_AXE | K::BARDICHE | K::TRIDENT => dice(2, 4),
            K::TSURUGI | K::DWARVISH_MATTOCK | K::TWO_HANDED_SWORD => dice(2, 6),
            _ => None,
        }
    } else {
        match otyp {
            K::IRON_CHAIN
            | K::CROSSBOW_BOLT
            | K::MACE
            | K::SILVER_MACE
            | K::WAR_HAMMER
            | K::FLAIL
            | K::SPETUM
            | K::TRIDENT => one,
            K::BATTLE_AXE
            | K::BARDICHE
            | K::BILL_GUISARME
            | K::GUISARME
            | K::LUCERN_HAMMER
            | K::MORNING_STAR
            | K::RANSEUR
            | K::BROADSWORD
            | K::ELVEN_BROADSWORD
            | K::RUNESWORD
            | K::VOULGE => dice(1, 4),
            K::ACID_VENOM => dice(1, 6),
            _ => None,
        }
    }
}

/// C `Is_weapon` in `hitval` and `dmgval`: a weapon or a weapon-tool.
fn is_weapon(obj: &WeaponObj) -> bool {
    obj.class == ItemClass::Weapon || is_weptool(obj.class, obj.skill)
}

/// The skill used with `obj` (`None` is bare hands); `None` for C's `P_NONE`.
// C: weapon.c weapon_type
pub(crate) fn weapon_type(obj: Option<&WeaponObj>) -> Option<Skill> {
    let Some(obj) = obj else {
        return Some(Skill::BareHanded);
    };
    if !matches!(
        obj.class,
        ItemClass::Weapon | ItemClass::Tool | ItemClass::Gem
    ) {
        return None;
    }
    obj.skill.map(|(skill, _)| skill)
}

impl SimulationWorld {
    /// The object `id` as C's weapon code reads it.
    pub(crate) fn weapon_obj(&self, id: ItemId) -> Option<WeaponObj> {
        let item = self.arena.items.get(id)?;
        let def = resolve_item_def(item, &self.ruleset);
        let otyp = def.and_then(|d| d.id);
        Some(WeaponObj {
            id,
            otyp,
            class: item.class,
            skill: otyp.and_then(item_skill_id),
            spe: i32::from(item.enchantment),
            blessed: item.buc == Buc::Blessed,
            erosion: i32::from(self.greatest_erosion(id)),
            sdam: def.map_or(0, |d| d.damage_small.1),
            ldam: def.map_or(0, |d| d.damage_large.1),
            owt: item.weight,
            artifact: item.artifact_id.clone(),
            hitbon: def.map_or(0, |d| i32::from(d.hitbon())),
            material: def.map_or(Material::NoMaterial, |d| self.def_material(d)),
            bimanual: def.is_some_and(|d| d.bimanual()),
            quan: item.quantity,
            lit: item.obj.lamplit && self.artifact_light(id),
        })
    }

    /// The target `mon` as C's weapon code reads it.
    pub(crate) fn weapon_target(&self, id: ActorId) -> Target {
        let mon = &self.arena.actors[id];
        let ptr = self.ruleset.monster_for_actor(mon);
        Target {
            hates_blessings: vampshifter(mon) || ptr.is_some_and(hates_blessings),
            hates_silver: self.mon_hates_silver(id),
            ..target_of(id, ptr, mon.coord)
        }
    }

    /// The hero as a weapon's target (C `&gy.youmonst`).
    pub(crate) fn hero_target(&self) -> Target {
        target_of(self.player_id, self.youmonst_data(), self.hero_coord())
    }
}

/// The species `def` at `at` as C's weapon code reads it.
fn target_of(id: ActorId, def: Option<&MonsterDef>, at: Coord) -> Target {
    {
        let flag = |f: &str| def.is_some_and(|d| d.has_flag(f));
        let species = def.and_then(|d| d.id);
        let mlet = def.map_or(' ', |d| d.glyph);
        // C hates_silver (mondata.c:524)
        let hates_silver = flag("were")
            || mlet == 'V'
            || flag("demon")
            || species == Some(MonsterSpeciesId::SHADE)
            || (mlet == 'i' && species != Some(MonsterSpeciesId::TENGU));
        Target {
            id,
            species,
            big: def.is_some_and(|d| d.size >= MonsterSize::Large),
            mlet,
            hates_blessings: def.is_some_and(hates_blessings),
            swimmer: flag("swim"),
            passes_walls: flag("wallwalk"),
            thick_skinned: flag("thick_hide"),
            hates_silver,
            hates_light: def.is_some_and(hates_light),
            shade: species == Some(MonsterSpeciesId::SHADE),
            at,
        }
    }
}

impl SimulationWorld {
    /// The to-hit bonus of `otmp` against `mon`.
    // C: weapon.c hitval
    pub(crate) fn hitval(&mut self, otmp: &WeaponObj, mon: &Target) -> i32 {
        let mut tmp = 0;
        let is_weapon = is_weapon(otmp);
        if is_weapon {
            tmp += otmp.spe;
        }
        // Put weapon-specific "to hit" bonuses in below:
        tmp += otmp.hitbon;
        if is_weapon && otmp.blessed && mon.hates_blessings {
            tmp += 2;
        }
        // C kebabable[]: S_XORN, S_DRAGON, S_JABBERWOCK, S_NAGA, S_GIANT.
        let is_spear = otmp.class == ItemClass::Weapon && otmp.skill == Some((Skill::Spear, false));
        if is_spear && matches!(mon.mlet, 'X' | 'D' | 'J' | 'N' | 'H') {
            tmp += 2;
        }
        if otmp.otyp == Some(K::TRIDENT) && mon.swimmer {
            if self.is_pool(mon.at) {
                tmp += 4;
            } else if mon.mlet == ';' || mon.mlet == 'S' {
                tmp += 2;
            }
        }
        if weapon_or_tool_of(otmp, Skill::PickAxe) && (mon.passes_walls && mon.thick_skinned) {
            tmp += 2;
        }
        if otmp.artifact.is_some() {
            tmp += self.spec_abon(otmp.id, mon.id);
        }
        tmp
    }

    /// The damage of `otmp` against `mon`: its die, the extra dice of
    /// C's two switches, its enchantment, the blessed and axe bonuses and
    /// its erosion.
    // C: weapon.c dmgval
    pub(crate) fn dmgval(&mut self, otmp: &WeaponObj, mon: &Target) -> i32 {
        if otmp.otyp == Some(K::CREAM_PIE) {
            return 0;
        }
        let mut tmp = if mon.big {
            self.dmgval_large(otmp)
        } else {
            self.dmgval_small(otmp)
        };
        if is_weapon(otmp) {
            tmp += otmp.spe;
            // negative enchantment mustn't produce negative damage
            if tmp < 0 {
                tmp = 0;
            }
        }
        if otmp.material <= Material::Leather && mon.thick_skinned {
            // thick-skinned or scaled creatures don't feel it
            tmp = 0;
        }
        if mon.shade && !self.shade_glare(otmp.id) {
            tmp = 0;
        }
        if otmp.otyp == Some(K::HEAVY_IRON_BALL) && tmp > 0 {
            tmp = self.heavy_iron_ball(otmp, tmp);
        }
        let ball_or_chain = matches!(otmp.class, ItemClass::Ball | ItemClass::Chain);
        if is_weapon(otmp) || otmp.class == ItemClass::Gem || ball_or_chain {
            tmp += self.dmgval_bonus(otmp, mon);
        }
        if tmp > 0 {
            tmp -= otmp.erosion;
            if tmp < 1 {
                tmp = 1;
            }
        }
        tmp
    }

    /// `dmgval` against a large monster: `rnd(oc_wldam)` and C's extra dice.
    fn dmgval_large(&mut self, otmp: &WeaponObj) -> i32 {
        self.dmgval_dice(otmp.ldam, otmp.otyp, true)
    }

    /// `dmgval` against a small monster: `rnd(oc_wsdam)` and C's extra dice.
    fn dmgval_small(&mut self, otmp: &WeaponObj) -> i32 {
        self.dmgval_dice(otmp.sdam, otmp.otyp, false)
    }

    fn dmgval_dice(&mut self, sides: u32, otyp: Option<K>, large: bool) -> i32 {
        let mut tmp = 0;
        if sides > 0 {
            tmp = self.rnd(sides) as i32;
        }
        let Some(extra) = otyp.and_then(|otyp| dmgval_extra(otyp, large)) else {
            return tmp;
        };
        tmp += match extra.n {
            0 => 0,
            1 => self.rnd(extra.d) as i32,
            n => self.d(n, extra.d) as i32,
        };
        tmp + extra.plus
    }

    /// "very heavy iron ball": `rnd(4 * wt)` more per `WT_IRON_BALL_INCR`
    /// (160) over its base weight, at most 25.
    fn heavy_iron_ball(&mut self, otmp: &WeaponObj, mut tmp: i32) -> i32 {
        let base = self.ruleset.item_by_id(K::HEAVY_IRON_BALL);
        let mut wt = base.map_or(0, |d| d.weight) as i32;
        if otmp.owt as i32 > wt {
            wt = (otmp.owt as i32 - wt) / 160;
            tmp += self.rnd((4 * wt) as u32) as i32;
            if tmp > 25 {
                tmp = 25;
            }
        }
        tmp
    }

    /// `dmgval`'s weapon-against-monster-type bonus: blessed against undead
    /// and demons, an axe against a wood golem, silver, and the light of an
    /// artifact against a gremlin.
    fn dmgval_bonus(&mut self, otmp: &WeaponObj, mon: &Target) -> i32 {
        let mut bonus = 0;
        if otmp.blessed && mon.hates_blessings {
            bonus += self.rnd(4) as i32;
        }
        if weapon_or_tool_of(otmp, Skill::Axe) && mon.species == Some(MonsterSpeciesId::WOOD_GOLEM)
        {
            bonus += self.rnd(4) as i32;
        }
        if otmp.material == Material::Silver && mon.hates_silver {
            bonus += self.rnd(20) as i32;
        }
        if otmp.lit && mon.hates_light {
            bonus += self.rnd(8) as i32;
        }
        // if the weapon is going to get a double damage bonus, adjust this
        // bonus so that effectively it's added after the doubling
        if bonus > 1 && otmp.artifact.is_some() && self.spec_dbon(otmp.id, mon.id, 25).0 >= 25 {
            bonus = (bonus + 1) / 2;
        }
        bonus
    }
}

/// C `ammo_and_launcher(a, l)`: `a` is ammunition for the launcher `l`.
pub(crate) fn ammo_and_launcher(a: &WeaponObj, l: Option<&WeaponObj>) -> bool {
    // C matching_launcher: oc_skill == -objects[l].oc_skill
    is_ammo(a.class, a.skill)
        && l.is_some_and(
            |l| matches!((a.skill, l.skill), (Some((s, true)), Some((t, false))) if s == t),
        )
}
