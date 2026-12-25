//! Explosions (C explode.c): `explode`, `explosionmask`,
//! `engulfer_explosion_msg`, `adtyp_to_expltype` and `mon_explodes`.

mod boom;
mod hero;

use nethacked_arena::{ActorId, HowLost, ItemId};
use nethacked_data::attack_tables::{EXPL_FIERY, EXPL_FROSTY, EXPL_MAGICAL, EXPL_NOXIOUS};
use nethacked_data::mondata;
use nethacked_i18n::grammar::{an, s_suffix};
use nethacked_types::{Attack, Coord, DamageType, ItemClass};

use crate::events::GameEvent;
use crate::monnam::mon_pmname;
use crate::ray::{bz_m_breath, bz_ofs_ad, c_oclass, PHYS_EXPL_TYPE};
use crate::world::SimulationWorld;

/// C `MAXOCLASSES` (objclass.h:141): one past `VENOM_CLASS`.
const MAXOCLASSES: i32 = c_oclass(ItemClass::Venom) + 1;
/// C `BURNING_OIL` (objclass.h:153): burning oil explodes.
pub const BURNING_OIL: i32 = MAXOCLASSES + 1;
/// C `MON_EXPLODE` (objclass.h:154): a monster explodes.
pub const MON_EXPLODE: i32 = MAXOCLASSES + 2;
/// C `TRAP_EXPLODE` (objclass.h:155): a trap explodes.
pub const TRAP_EXPLODE: i32 = MAXOCLASSES + 3;
/// C `ZT_SPELL(ZT_FIRE)`: the zap type of burning oil.
pub(crate) const ZT_SPELL_O_FIRE: i32 = 11;

impl SimulationWorld {
    /// C `explode(x, y, type, dam, olet, expltype)` (explode.c:199): a blast
    /// of `kind` (a zap type; `-otyp` of a wand that breaks) at `at` and
    /// the eight squares around it, of `dam`; `olet` the object class, or
    /// `BURNING_OIL`, `MON_EXPLODE`, `TRAP_EXPLODE`; `expltype` its
    /// colour, negative when the monster at `at` is the hero's victim.
    /// C's `svk.killer.name` that a `MON_EXPLODE` names the blast with is
    /// empty here: only [`Self::mon_explodes`] sets it.
    // C: explode.c explode
    pub fn explode(
        &mut self,
        at: Coord,
        kind: i32,
        dam: i32,
        olet: i32,
        expltype: i32,
        events: &mut Vec<GameEvent>,
    ) {
        self.explode_as(at, kind, dam, olet, expltype, "", events);
    }

    /// C `splatter_burning_oil(x, y, diluted_oil)`: a fiery blast of oil.
    // C: explode.c splatter_burning_oil
    pub(crate) fn splatter_burning_oil(
        &mut self,
        at: Coord,
        diluted_oil: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let dmg = self.d(if diluted_oil { 3 } else { 4 }, 4) as i32;
        self.explode(at, ZT_SPELL_O_FIRE, dmg, BURNING_OIL, EXPL_FIERY, events);
    }

    /// C `explode_oil(obj, x, y)`: a lit potion of oil explodes; it goes out
    /// first, before the blast may kill the hero.
    // C: explode.c explode_oil
    pub(crate) fn explode_oil(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let diluted_oil = self.arena.items[obj].obj.odiluted;
        self.end_burn(obj, true);
        self.arena.items[obj].obj.how_lost = HowLost::Exploding;
        self.splatter_burning_oil(at, diluted_oil, events);
    }

    /// C `mon_explodes(mon, mattk)` (explode.c:1019): `mon` dies and
    /// explodes in a real explosion (a sphere, a gas spore).
    // C: explode.c mon_explodes
    pub fn mon_explodes(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let dmg = if mattk.n != 0 {
            self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32
        } else if mattk.d != 0 {
            let mlevel = self.mdat(mon).map_or(0, |d| d.level);
            self.d(mlevel + 1, u32::from(mattk.d)) as i32
        } else {
            0
        };
        // a 'monster breath' type for the explosions, the closest analogue
        let kind = match (mattk.ad, bz_ofs_ad(mattk.ad)) {
            (DamageType::Phys, _) => PHYS_EXPL_TYPE,
            (_, Some(ofs)) => bz_m_breath(ofs),
            // impossible("unknown type for mon_explode %d")
            _ => return,
        };
        let shifts = |w: &Self, m: usize| mondata::is_shapeshifter(&w.ruleset.monsters[m]);
        let recent_altform =
            (self.cham_of(mon).filter(|&c| shifts(self, c))).and_then(|_| self.mdat(mon).cloned());
        // Kill it now so it won't appear to be caught in its own explosion.
        if self.arena.actors[mon].hp > 0 {
            self.mondead(mon, events);
        }
        // svk.killer.name, used in explode()'s messages
        let pm = mon_pmname(self.mdat(mon), &self.arena.actors[mon]);
        let killer = match recent_altform {
            Some(alt) if self.mdat(mon).is_some_and(mondata::is_shapeshifter) => {
                let shape = mon_pmname(Some(&alt), &self.arena.actors[mon]);
                format!("explosion of {} morphed into {}", an(&pm), an(&shape))
            }
            _ => format!("{} explosion", s_suffix(&pm)),
        };
        let at = self.arena.actors[mon].coord;
        let expltype = adtyp_to_expltype(mattk.ad);
        self.explode_as(at, kind, dmg, MON_EXPLODE, expltype, &killer, events);
    }
}

/// C `adtyp_to_expltype(adtyp)` (explode.c:987): the colour of an
/// explosion of `adtyp`.
// C: explode.c adtyp_to_expltype
pub fn adtyp_to_expltype(adtyp: DamageType) -> i32 {
    use DamageType as D;
    match adtyp {
        // no electric explosion type: magical is the next best thing
        D::Elec | D::Spell | D::DrainEnergy | D::Disenchant => EXPL_MAGICAL,
        D::Fire => EXPL_FIERY,
        D::Cold => EXPL_FROSTY,
        D::DrainStr | D::DrainDex | D::DrainCon | D::Disease | D::Pestilence | D::Phys => {
            EXPL_NOXIOUS
        }
        // impossible("adtyp_to_expltype: bad explosion type %d")
        _ => EXPL_FIERY,
    }
}
