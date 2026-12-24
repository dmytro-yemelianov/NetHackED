//! C zap.c `revive`: the creature of a corpse lives again.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::corpses::CorpseDefinition;
use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{capitalize_first, Messages};
use nethacked_types::{Coord, Tile, COLNO, CORPSTAT_FEMALE, CORPSTAT_GENDER, CORPSTAT_MALE, ROWNO};

use super::REVIVED;
use crate::attack_state::PlnMsg;
use crate::eat::Victual;
use crate::events::GameEvent;
use crate::mdeath::NO_NC_FLAGS;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::occupation::Occupation;
use crate::world::{say, SimulationWorld};

/// C `find_mid`'s `FM_FMON`: look among the monsters of the level.
pub(crate) const FM_FMON: u32 = 0x01;

impl SimulationWorld {
    /// C `revive(corpse, by_hero)`: the creature of the corpse `id` lives
    /// again, where the corpse is or next to it, and the corpse is gone.
    // C: zap.c revive
    pub(crate) fn revive(
        &mut self,
        id: ItemId,
        by_hero: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let montype = self.corpsenm(id)?;
        self.cant_finish_meal(id, events);
        let mut at = self.revival_place(id)?;
        let rules = Arc::clone(&self.ruleset);
        let mptr = &rules.monsters[montype];
        if self.mon_at(at).is_some() {
            at = self.enexto(at, mptr).unwrap_or(at);
        }
        let dry_eel = mptr.glyph == ';' && !self.level.get_tile(at).is_pool();
        if self.arena.items[id].corpse_no_revive || dry_eel {
            if self.cansee(at) {
                let the = Cxn {
                    pfx_the: true,
                    ..Cxn::default()
                };
                let name = capitalize_first(&self.corpse_xname(id, "", the));
                say(events, &Messages::twitches_feebly(&name, self.locale));
            }
            return None;
        }
        let mon = self.revived_form(id, montype, at, events)?;
        // hiders shouldn't already be re-hidden when they revive
        self.arena.actors[mon].mon.mundetected = false;
        if self.arena.actors[mon].mon.m_ap_type != Default::default() {
            self.seemimic(mon, events);
        }
        let one_of = self.arena.items[id].quantity > 1;
        let one = if one_of { self.splitobj(id, 1) } else { id };
        if by_hero {
            self.revived_by_hero(one, one_of, mon, events);
        }
        self.recorporealize(one, mon, events);
        self.leave_the_corpse(one, mon, events);
        Some(mon)
    }

    /// C `cant_finish_meal(corpse)`: the corpse she is eating gets up; the
    /// meal stops, and does not use the corpse up.
    // C: eat.c cant_finish_meal
    fn cant_finish_meal(&mut self, corpse: ItemId, events: &mut Vec<GameEvent>) {
        let eats = matches!(self.moveloop.occupation, Some(Occupation::Eating(_)));
        if !eats || self.moveloop.victual.piece != Some(corpse) {
            return;
        }
        // normally performed by done_eating()
        self.moveloop.victual = Victual::default();
        let oeaten = &mut self.arena.items[corpse].obj.oeaten;
        *oeaten = (*oeaten).max(1); // see consume_oeaten()
        if let Some(Occupation::Eating(food)) = self.moveloop.occupation.take() {
            say(events, &Messages::stop_eating(&food, self.locale));
        }
        self.nomul(); // the rest of stop_occupation()
        self.newuhs(self.player_nutrition, false, events);
    }

    /// `revive`: the monster itself, a zombie or a doppelganger for one that
    /// cannot come back, the very one that died, or a new one.
    // C: part of zap.c revive
    fn revived_form(
        &mut self,
        id: ItemId,
        montype: Mndx,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let item = self.arena.items[id].clone();
        let sex = match item.enchantment & CORPSTAT_GENDER {
            CORPSTAT_FEMALE => MmFlags::FEMALE,
            CORPSTAT_MALE => MmFlags::MALE,
            _ => MmFlags::NONE,
        };
        if let Some(instead) = self.cant_revive(montype, id) {
            let flags = MmFlags((REVIVED | sex).0 & !MmFlags::NOCOUNTBIRTH.0);
            let mon = self.makemon(Some(instead), Some(at), flags, events)?;
            // skip ghost handling
            self.arena.items[id].obj.free_omid();
            self.arena.items[id].saved_monster_traits = None; // free_omonst
            if self.cham_of(mon) == self.species_index(M::DOPPELGANGER) {
                // change shape to match the corpse
                self.newcham(mon, Some(montype), NO_NC_FLAGS, false, events);
            } else if self.mdat(mon).is_some_and(|d| d.glyph == 'Z') {
                let m = &mut self.arena.actors[mon];
                (m.hp, m.max_hp) = (100, 100);
                self.mon_adjust_speed(mon, 2, None, events); // MFAST
            }
            return Some(mon);
        }
        if item.saved_monster_traits.is_none() {
            return self.makemon(Some(montype), Some(at), REVIVED | sex, events);
        }
        let rules = Arc::clone(&self.ruleset);
        let CorpseDefinition::Owned(def) = rules.corpse_revival_definition(&item) else {
            return None;
        };
        let species = rules.monsters.iter().position(|d| std::ptr::eq(d, def))?;
        let mon = self.montraits(&item, species, (at, false), events)?;
        let m = &self.arena.actors[mon];
        if m.tameness > 0 && !m.mon.isminion {
            self.wary_dog(mon, true, events);
        }
        Some(mon)
    }

    /// `revive`: she sees the corpse glow, and a shop charges her for it.
    // C: part of zap.c revive
    fn revived_by_hero(
        &mut self,
        corpse: ItemId,
        one_of: bool,
        mtmp: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(at) = self
            .get_obj_location(corpse)
            .or_else(|| self.held_at(corpse))
        else {
            return;
        };
        let owned = match self.is_carried(corpse) {
            true => self.arena.items[corpse].obj.unpaid,
            false => !self.arena.items[corpse].obj.no_charge,
        };
        let mut shkp = None;
        if self.costly_spot(at) && owned {
            let room = self.in_rooms(at, SHOPBASE).first().copied();
            shkp = room.and_then(|r| self.shop_keeper(r));
        }
        if self.cansee(at) {
            let whose = self.shk_your(corpse);
            let no_pfx = Cxn {
                no_pfx: true,
                ..Cxn::default()
            };
            // force plural
            self.arena.items[corpse].quantity += u32::from(one_of);
            let name = self.corpse_xname(corpse, "", no_pfx);
            self.arena.items[corpse].quantity -= u32::from(one_of);
            let line = Messages::glows_iridescently(one_of, &whose, &name, self.locale);
            self.say_flagged(events, &line, PlnMsg::ObjGlows);
        } else if shkp.is_some() {
            // need some prior description of the corpse since
            // stolen_value() will refer to the object as "it"
            say(events, Messages::corpse_resuscitated(self.locale));
        }
        // don't charge for shopkeeper's own corpse if we just revived him
        if let Some(shkp) = shkp.filter(|s| *s != mtmp) {
            let peaceful = self.arena.actors[shkp].is_peaceful;
            self.stolen_value(corpse, at, peaceful, false, events);
        }
    }

    /// Where the outermost container of the object is.
    // C: zap.c get_container_location
    fn held_at(&self, obj: ItemId) -> Option<Coord> {
        match self.arena.items[obj].location {
            ItemLocation::InContainer(sack) => {
                self.get_obj_location(sack).or_else(|| self.held_at(sack))
            }
            _ => None,
        }
    }

    /// `revive`: an active ghost goes back into its body.
    // C: part of zap.c revive
    fn recorporealize(&mut self, corpse: ItemId, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let Some(m_id) = self.arena.items[corpse].obj.omid else {
            return;
        };
        let is_ghost = |g: &ActorId| self.mdat(*g).is_some_and(|d| d.id == Some(M::GHOST));
        if let Some(ghost) = self.find_mid(m_id, FM_FMON).filter(is_ghost) {
            let rec = self.arena.actors[ghost].clone();
            if self.canseemon(&rec) {
                let view = self.monster_view(ghost);
                say(events, &Messages::drawn_into_its_body(&view, self.locale));
            }
            // transfer the ghost's inventory along with it
            for otmp in self.minvent(ghost) {
                self.obj_extract_self(otmp);
                self.add_to_minv(mtmp, otmp, events);
            }
            // tame the revived monster if its ghost was tame
            let tame = self.arena.actors[mtmp].tameness > 0;
            if rec.tameness > 0 && !tame && self.tamedog(mtmp, None, false, events) {
                self.set_mtame(mtmp, rec.tameness);
            }
            // was ghost, now alive, it's all very confusing
            self.arena.actors[mtmp].mon.mconf = true;
            // separate ghost monster no longer exists
            self.mongone(ghost, events);
        }
        self.arena.items[corpse].obj.free_omid();
    }

    /// C `find_mid(nid, fmflags)`: the monster of that number.
    // not modelled: FM_MIGRATE and FM_MYDOGS, the ones off the level have no
    // ActorId (M8)
    // C: light.c find_mid
    pub(crate) fn find_mid(&self, nid: u32, fmflags: u32) -> Option<ActorId> {
        const FM_YOU: u32 = 0x08;
        if fmflags & FM_YOU != 0 && nid == 1 {
            return Some(self.player_id);
        }
        let live = |m: &ActorId| {
            let m = &self.arena.actors[*m];
            !m.is_dead && m.mon.m_id == nid
        };
        let on_level = (fmflags & FM_FMON != 0).then(|| self.fmon());
        on_level.and_then(|mons| mons.into_iter().find(live))
    }

    /// Where the corpse `id` may give its creature back: on the floor, in a
    /// pack, or in a container that is open, not deep inside others, no
    /// statue, and one time in 40 a bag of holding. A zombie, or a buried
    /// corpse that revives by itself, may dig itself out of the ground, but not
    /// out of a buried container.
    // C: zap.c revive
    fn revival_place(&mut self, id: ItemId) -> Option<Coord> {
        let mut location = self.arena.items[id].location.clone();
        let mut parents: Vec<ItemId> = Vec::new();
        while let ItemLocation::InContainer(parent) = location {
            if parents.contains(&parent) {
                return None;
            }
            parents.push(parent);
            location = self.arena.items.get(parent)?.location.clone();
        }
        let at = match location {
            ItemLocation::Floor(at) => at,
            ItemLocation::CarriedBy(who) => {
                self.arena.actors.get(who).filter(|a| !a.is_dead)?.coord
            }
            ItemLocation::Buried(at) if parents.is_empty() && self.digs_itself_out(id, at) => at,
            _ => return None,
        };
        if at.x == 0 || at.x >= COLNO || at.y >= ROWNO {
            return None;
        }
        if let Some(&holder) = parents.first() {
            let container = &self.arena.items[holder];
            let held = container.is_bag_of_holding;
            // C container_nesting counts the parents of the container itself
            if container.locked
                || parents.len() > 3
                || self.otyp(holder) == Some(K::STATUE)
                || (held && self.rn2(40) != 0)
            {
                return None;
            }
        }
        Some(at)
    }

    /// C `is_zomb` of the buried corpse `id`, and `zombie_can_dig(x, y)`: no
    /// trap is at `at`, and the ground is soft.
    // C: zap.c revive, zombie_can_dig
    fn digs_itself_out(&self, id: ItemId, at: Coord) -> bool {
        let body = self.corpsenm(id).map(|m| &self.ruleset.monsters[m]);
        body.is_some_and(|d| d.glyph == 'Z' || mondata::is_reviver(d))
            && !self.level.traps.contains_key(&at)
            && matches!(
                self.level.get_tile(at),
                Tile::Room | Tile::Corr | Tile::Grave { .. }
            )
    }

    /// The end of C `revive`: the creature shows itself, with the wounds of a
    /// corpse that was eaten from and its name, and the corpse is gone.
    // C: zap.c revive
    fn leave_the_corpse(&mut self, one: ItemId, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.arena.items[one].obj.oeaten > 0 {
            let hp = self.arena.actors[mon].hp;
            self.arena.actors[mon].hp = self.eaten_stat(hp, one);
        }
        let def = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let unique = def.is_some_and(mondata::unique_corpstat);
        if let Some(name) = self.arena.items[one].obj.oname.clone().filter(|_| !unique) {
            self.christen_monst(mon, &name);
        }
        self.arena.actors[mon].mon.mrevived = true;
        self.forget_rot_corpse_references(one);
        match self.arena.items[one].location {
            ItemLocation::CarriedBy(who) if who == self.player_id => self.useup(one),
            ItemLocation::CarriedBy(who) => self.m_useup(who, one, events),
            // not useupf(), which charges; a Rider's corpse goes too
            ItemLocation::Floor(_) => self.delobj_core(one, true, events),
            _ => {
                self.arena.set_location(one, ItemLocation::Limbo);
                self.obfree(one);
            }
        }
    }
}
