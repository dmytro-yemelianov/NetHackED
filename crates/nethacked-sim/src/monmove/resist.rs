//! What a monster resists (C mondata.c `Resists_Elem`, `resists_magm`,
//! `defended`, `mon_hates_silver`) and how it is aligned, as the walk needs
//! them: traps that do not harm it, objects it may touch.

use nethacked_arena::{ActorId, ActorRecord, ActorSpecies, ItemRecord};
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_types::{DamageType, MResist};

use crate::actions::equipment::resolve_item_def;
use crate::minion::A_LAWFUL;
use crate::world::SimulationWorld;

/// C `dmgtype(ptr, dtyp)`: one of the attacks does `dtyp` damage.
// C: mondata.c dmgtype
pub fn dmgtype(ptr: &MonsterDef, dtyp: DamageType) -> bool {
    ptr.attacks.iter().any(|a| a.ad == dtyp)
}

/// C `hates_silver(ptr)`.
// C: mondata.c hates_silver
pub fn hates_silver(ptr: &MonsterDef) -> bool {
    is_were(ptr)
        || ptr.glyph == 'V'
        || is_demon(ptr)
        || ptr.id == Some(M::SHADE)
        || (ptr.glyph == 'i' && ptr.id != Some(M::TENGU))
}

/// The dragon part of `defends(adtyp, obj)` of C: whether scales or scale mail
/// of kind `armor` protect against `adtyp`. The silver ones protect against
/// no attack.
// not modelled: what get_artifact's row defends against (artifact powers, M7b)
// C: part of `defends` (artifact.c)
fn dragon_armor_defends(adtyp: DamageType, armor: K) -> bool {
    let scales = if (K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALE_MAIL).contains(&armor) {
        // convert mail to scales
        K(armor.0 + K::GRAY_DRAGON_SCALES.0 - K::GRAY_DRAGON_SCALE_MAIL.0)
    } else {
        armor
    };
    scales
        == match adtyp {
            DamageType::MagicMissile => K::GRAY_DRAGON_SCALES,
            DamageType::Hallucinate => K::GOLD_DRAGON_SCALES,
            DamageType::Fire => K::RED_DRAGON_SCALES,
            DamageType::Cold => K::WHITE_DRAGON_SCALES,
            DamageType::DrainStr | DamageType::Disease => K::GREEN_DRAGON_SCALES,
            DamageType::Sleep | DamageType::Paralyze => K::ORANGE_DRAGON_SCALES,
            DamageType::Disintegrate | DamageType::DrainLife => K::BLACK_DRAGON_SCALES,
            DamageType::Elec | DamageType::Slow => K::BLUE_DRAGON_SCALES,
            DamageType::Acid | DamageType::Stone => K::YELLOW_DRAGON_SCALES,
            _ => return false,
        }
}

/// C `obj->owornmask` of what a monster carries. (`SimulationWorld::owornmask`
/// is the hero's, from her slots.)
fn worn_where(obj: &ItemRecord) -> WornMask {
    WornMask(obj.obj.owornmask)
}

/// C `is_vampshifter(mon)`: the kind it changes from is a vampire.
// C: mondata.h is_vampshifter
pub(crate) fn vampshifter(mon: &ActorRecord) -> bool {
    matches!(&mon.mon.cham, Some(ActorSpecies::Vanilla(c))
    if matches!(
        M::from_c_name(c),
        Some(M::VAMPIRE | M::VAMPIRE_LEADER | M::VLAD_THE_IMPALER)
    ))
}

impl SimulationWorld {
    /// C `is_vampshifter(mon)` (monst.h:217): a vampire in any shape.
    // C: monst.h is_vampshifter
    pub fn is_vampshifter(&self, mon: ActorId) -> bool {
        if mon == self.player_id {
            let cham = self.hero.mcham.and_then(|c| self.ruleset.monsters.get(c));
            return cham.is_some_and(is_vampire);
        }
        self.arena.actors.get(mon).is_some_and(vampshifter)
    }

    /// C `mon_hates_silver(mon)`.
    // C: mondata.c mon_hates_silver
    pub fn mon_hates_silver(&self, mon: ActorId) -> bool {
        self.is_vampshifter(mon) || self.mdat(mon).is_some_and(hates_silver)
    }

    /// C `is_lminion(mon)` (monst.h:281): a lawful minion, by its god's
    /// alignment when it serves one (`mon_aligntyp`).
    // C: monst.h is_lminion
    pub fn is_lminion(&self, mon: ActorId) -> bool {
        let minion = self.mdat(mon).is_some_and(is_minion);
        minion && self.mon_aligntyp(&self.arena.actors[mon]) == A_LAWFUL
    }

    /// C `Resists_Elem(mon, propindx)` for a monster and the eight elements
    /// (`FIRE_RES` to `STONE_RES`): its own resistance, or a worn or wielded
    /// object's.
    // C: mondata.c Resists_Elem
    pub fn resists_elem(&self, mon: ActorId, propindx: Prop) -> bool {
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        debug_assert!((Prop::FireRes as u32..=Prop::StoneRes as u32).contains(&(propindx as u32)));
        let m = &self.arena.actors[mon].mon;
        let rsstmask = MResist(1 << (propindx as u32 - 1));
        if [mdat.resists, m.mextrinsics, m.mintrinsics]
            .iter()
            .any(|r| r.intersects(rsstmask))
        {
            return true;
        }
        // not modelled: an artifact that defends when wielded or carried (M7)
        self.worn_confers(mon, propindx)
            || (matches!(propindx, Prop::PoisonRes | Prop::AcidRes)
                && self.arena.items_carried_by(mon).into_iter().any(|o| {
                    // an apron confers two; oc_oprop has only one of them
                    worn_where(&self.arena.items[o]).intersects(WornMask::W_ARMC)
                        && self.otyp(o) == Some(K::ALCHEMY_SMOCK)
                }))
    }

    /// C `resists_magm(mon)` for a monster: general magic resistance.
    // C: mondata.c resists_magm
    pub fn resists_magm(&self, mon: ActorId) -> bool {
        // gray dragons, Angels, the Oracle, Yeenoghu; the Chromatic Dragon
        // not modelled: an artifact that defends when wielded or carried (M7)
        self.mdat(mon).is_some_and(|ptr| {
            dmgtype(ptr, DamageType::MagicMissile)
                || ptr.id == Some(M::BABY_GRAY_DRAGON)
                || dmgtype(ptr, DamageType::RandomBreath)
        }) || self.worn_confers(mon, Prop::Antimagic)
    }

    /// C `defended(mon, adtyp)` for a monster: a grown dragon is its own
    /// suit of scales; others wear them.
    // C: mondata.c defended
    pub fn defended(&self, mon: ActorId, adtyp: DamageType) -> bool {
        // not modelled: an artifact that defends when wielded (M7)
        let species = self.mdat(mon).and_then(|d| d.id);
        let dragon = species.filter(|id| (M::GRAY_DRAGON..=M::YELLOW_DRAGON).contains(id));
        let armor = match dragon {
            Some(id) => Some(K(K::GRAY_DRAGON_SCALES.0 + id.0 - M::GRAY_DRAGON.0)),
            None => self.otyp(self.which_armor(mon, WornMask::W_ARM)),
        };
        // Is_dragon_armor: the scale mails and the scales are neighbours
        armor
            .filter(|k| (K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALES).contains(k))
            .is_some_and(|k| dragon_armor_defends(adtyp, k))
    }

    /// Whether something `mon` wears or wields has `prop` as its `oc_oprop`.
    // C: mondata.c Resists_Elem, resists_magm
    fn worn_confers(&self, mon: ActorId, prop: Prop) -> bool {
        let slotmask = WornMask(
            WornMask::W_ARMOR.bits() | WornMask::W_ACCESSORY.bits() | WornMask::W_WEP.bits(),
        );
        self.arena.items_carried_by(mon).into_iter().any(|o| {
            worn_where(&self.arena.items[o]).intersects(slotmask)
                && resolve_item_def(&self.arena.items[o], &self.ruleset)
                    .is_some_and(|d| d.oprop == Some(prop))
        })
    }
}
