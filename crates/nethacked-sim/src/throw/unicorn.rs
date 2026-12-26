//! A gem thrown to a unicorn (C `dothrow.c` `gem_accept` and the branch of
//! `thitmonst` that leads to it), and how the unicorn leaves.

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_data::Material;
use nethacked_i18n::{GemGift, Messages};
use nethacked_types::ItemClass;

use super::Shot;
use crate::events::GameEvent;
use crate::peace::alignment_type;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether `mon` is a unicorn and `obj` a gem or a piece of glass thrown
    /// by hand: rocks, gray stones and a sling's shots are attacks.
    // C: part of `thitmonst` (dothrow.c), mondata.h is_unicorn
    pub(super) fn is_gift_to_unicorn(&self, mon: &ActorRecord, obj: &WeaponObj) -> bool {
        let def = self.ruleset.monster_for_actor(mon);
        // likes_gems is M2_JEWELS
        let unicorn = def.is_some_and(|d| d.glyph == 'u' && nethacked_data::mondata::likes_gems(d));
        unicorn
            && obj.class == ItemClass::Gem
            && self.material_of(obj.id) != Some(Material::Mineral)
            && !self.uslinging()
    }

    pub(crate) fn material_of(&self, obj: ItemId) -> Option<Material> {
        self.obj_idx(obj).map(|idx| self.oc_material_at(idx))
    }

    /// The unicorn `mon` catches the gem, unless it is helpless and the
    /// gem misses it. Returns whether the object is gone.
    // C: part of `thitmonst` (dothrow.c)
    pub(super) fn unicorn_catches(
        &mut self,
        (mon, defender): (ActorId, &ActorRecord),
        wobj: &WeaponObj,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // C helpless(mon): asleep or unable to move
        if defender.mon.msleeping || !defender.mon.mcanmove {
            self.tmiss(wobj, defender, shot, false, events);
            return false;
        }
        let obj = wobj.id;
        let tame = self.arena.actors[mon].is_tame;
        self.observe_for_name(obj);
        let what = self.the_xname(obj);
        let who = self.mon_nam(&self.arena.actors[mon]);
        let line = Messages::unicorn_catches(&who, &what, tame, self.locale);
        say(events, &line);
        !tame && self.gem_accept(mon, obj, events)
    }

    /// The unicorn judges the gem by what the hero knows of it: a real one
    /// changes her Luck, and glass she has a name for is refused. Then the
    /// unicorn leaves. Returns whether it took `obj`.
    // C: dothrow.c gem_accept
    fn gem_accept(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        self.arena.actors[mon].is_peaceful = true;
        self.arena.actors[mon].mon.mavenge = false;
        let who = self.mon_nam(&self.arena.actors[mon]);
        let def = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let maligntyp = def.map_or(0, |d| i32::from(d.maligntyp.signum()));
        let is_buddy = maligntyp == alignment_type(self.hero_alignment());
        let is_gem = self.material_of(obj) == Some(Material::Gemstone);
        let idx = self.obj_idx(obj);
        let name_known = idx.is_some_and(|idx| self.oc_name_known_at(idx));
        // object properly identified
        let identified = self.dknown(obj) && name_known;
        // making guesses
        let named = self.arena.items[obj].obj.oname.is_some();
        let guessed = named || idx.is_some_and(|idx| self.oc_uname_at(idx).is_some());
        let gift = match (is_gem, is_buddy) {
            (true, true) => {
                self.change_luck(match (identified, guessed) {
                    (true, _) => 5,
                    (false, true) => 2,
                    (false, false) => 1, // value completely unknown to @
                });
                GemGift::Gratefully
            }
            (true, false) => {
                let luck = match identified {
                    true => self.rn2(7) as i32 - 3,
                    false => self.rn2(3) as i32 - 1,
                };
                self.change_luck(luck);
                GemGift::Hesitatingly
            }
            (false, _) if identified || guessed => GemGift::Junk,
            (false, _) => GemGift::Graciously,
        };
        let taken = gift != GemGift::Junk;
        if taken {
            if self.hero_rooms.ushops[0] != 0 || self.arena.items[obj].obj.unpaid {
                self.check_shop_obj(obj, self.arena.actors[mon].coord, true, events);
            }
            self.mpickobj(mon, obj, events);
        }
        if !self.blind() {
            say(events, &Messages::unicorn_gift(&who, gift, self.locale));
        }
        self.rloc_unless_restricted(mon, events);
        taken
    }
}
