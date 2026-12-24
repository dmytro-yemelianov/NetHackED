//! The players that crowd the Astral Plane (C `mplayer.c`): their names, their armor and
//! their riches.

use nethacked_arena::{ActorId, ActorSex};
use nethacked_data::mplayer_tables::DEVELOPERS;
use nethacked_data::roles::{rank_of, role_stats};
use nethacked_data::{mondata, pmname, ItemKindId as K, MonGender, MonsterSpeciesId as M};
use nethacked_types::{Coord, COLNO, ROWNO};

use super::Outfit;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `num` monster players of random roles at random free places of the level. No place in
    /// 50 tries ends it.
    // C: mplayer.c create_mplayers
    pub(crate) fn create_mplayers(&mut self, num: u32, special: bool, events: &mut Vec<GameEvent>) {
        for _ in 0..num {
            let roles = u32::from(M::WIZARD.0 - M::ARCHEOLOGIST.0) + 1;
            let role = M(self.rn1(roles, i32::from(M::ARCHEOLOGIST.0)) as u16);
            let Some(ptr) = self.species_index(role) else {
                return;
            };
            let Some(at) = self.mplayer_place(ptr) else {
                return;
            };
            let _ = self.mk_mplayer(Some(ptr), at, special, events);
        }
    }

    // C: part of create_mplayers (mplayer.c)
    fn mplayer_place(&mut self, ptr: usize) -> Option<Coord> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        for tryct in 0.. {
            let x = self.rn1(COLNO as u32 - 4, 2);
            let y = self.rnd(ROWNO as u32 - 2) as i32;
            let at = isok(x, y)?;
            if self.goodpos(at, Some(&rules.monsters[ptr]), MmFlags::NONE) {
                return (tryct <= 50).then_some(at);
            }
            if tryct > 50 {
                break;
            }
        }
        None
    }

    /// A developer's name that no monster player of the level begins with. The table's last,
    /// "", every one of them does.
    // C: mplayer.c dev_name
    fn dev_name(&mut self) -> Option<&'static str> {
        let taken: Vec<String> = (self.fmon().into_iter())
            .filter(|&m| {
                let def = self.ruleset.monster_for_actor(&self.arena.actors[m]);
                def.is_some_and(mondata::is_mplayer)
            })
            .map(|m| self.arena.actors[m].mon.mgivenname.clone())
            .map(Option::unwrap_or_default)
            .collect();
        for _ in 0..100 {
            let name = DEVELOPERS[self.rn2(DEVELOPERS.len() as u32) as usize];
            if !taken.iter().any(|t| t.starts_with(name)) {
                return Some(name);
            }
        }
        None
    }

    /// The name of a special one and her title: a role of women alone has a woman's name, and
    /// Janet is a woman in every role.
    // C: mplayer.c get_mplname
    pub(super) fn get_mplname(&mut self, mtmp: ActorId) -> String {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = rules.monster_for_actor(&self.arena.actors[mtmp]);
        let fmlkind = def.is_some_and(mondata::is_female);
        // typed: C compares the name (mplayer.c:81)
        let janet = "Janet";
        // typed: C's own names of who has no developer's (mplayer.c:80)
        let (eve, adam, maud) = ("Eve", "Adam", "Maud");
        let name = match self.dev_name() {
            None if fmlkind => eve,
            None => adam,
            Some(name) if fmlkind && name != janet => match self.rn2(2) {
                0 => eve,
                _ => maud,
            },
            Some(name) => name,
        };
        let female = fmlkind || name == janet;
        let m = &mut self.arena.actors[mtmp];
        m.sex = Some(if female {
            ActorSex::Female
        } else {
            ActorSex::Male
        });
        let role = def.and_then(|def| role_stats(pmname(def.id?, MonGender::Male)));
        let rank = role.map_or("", |role| rank_of(role, m.level, female));
        format!("{name} the {rank}")
    }

    /// What a special one has beside the weapon.
    // C: part of mk_mplayer (mplayer.c)
    pub(super) fn mplayer_special_outfit(
        &mut self,
        mtmp: ActorId,
        outfit: &Outfit,
        events: &mut Vec<GameEvent>,
    ) {
        if self.rn2(10) == 0 {
            let stone = match self.rn2(3) {
                0 => K::LOADSTONE,
                _ => K::LUCKSTONE,
            };
            self.mongets(mtmp, stone, events);
        }
        for piece in [outfit.armor, outfit.cloak, outfit.helm, outfit.shield] {
            self.mk_mplayer_armor(mtmp, piece, events);
        }
        if outfit.weapon == Some(K::WAR_HAMMER) {
            // valkyrie: wimpy weapon or Mjollnir
            self.mk_mplayer_armor(mtmp, Some(K::GAUNTLETS_OF_POWER), events);
        } else if self.rn2(8) != 0 {
            let gloves = self.rnd_class(K::LEATHER_GLOVES, K::GAUNTLETS_OF_DEXTERITY);
            self.mk_mplayer_armor(mtmp, Some(gloves), events);
        }
        if self.rn2(8) != 0 {
            let boots = self.rnd_class(K::LOW_BOOTS, K::LEVITATION_BOOTS);
            self.mk_mplayer_armor(mtmp, Some(boots), events);
        }
        self.m_dowear(mtmp, true, events);

        let quan = match self.rn2(3) {
            0 => self.rn2(16),
            _ => self.rn2(3),
        };
        for _ in 0..quan {
            let gem = self.rnd_class(K::DILITHIUM_CRYSTAL, K::JADE);
            self.mongets(mtmp, gem, events);
        }
        let gold = self.rn2(1000);
        self.mkmonmoney(mtmp, gold, events);
        for _ in 0..self.rn2(10) {
            let otmp = self.mkobj(None, false);
            self.mpickobj(mtmp, otmp, events);
        }
    }

    // C: mplayer.c mk_mplayer_armor
    fn mk_mplayer_armor(&mut self, mon: ActorId, typ: Option<K>, events: &mut Vec<GameEvent>) {
        let Some(typ) = typ else {
            return;
        };
        let obj = self.mksobj(typ, false, false);
        let item = &mut self.arena.items[obj];
        (item.erosion, item.obj.oeroded2) = (0, 0);
        if self.rn2(3) == 0 {
            self.arena.items[obj].proofed = true;
        }
        if self.rn2(3) == 0 {
            self.curse(obj);
        }
        if self.rn2(3) == 0 {
            self.bless(obj);
        }
        // the same chances of a plus as usual
        let spe = if self.rn2(10) == 0 {
            -(self.rnd(3) as i32)
        } else if self.rn2(3) != 0 {
            self.rn2(5) as i32
        } else {
            self.rn1(4, 4)
        };
        self.arena.items[obj].enchantment = spe as i8;
        self.mpickobj(mon, obj, events);
    }
}
