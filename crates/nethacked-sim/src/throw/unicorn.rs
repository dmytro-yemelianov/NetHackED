//! A gem thrown to a unicorn (C `dothrow.c` `gem_accept` and the branch of
//! `thitmonst` that leads to it), and how the unicorn leaves.

use nethacked_arena::{ActorId, ActorRecord, HowLost, ItemId, ItemLocation};
use nethacked_data::Material;
use nethacked_i18n::{GemGift, Messages, Reappears};
use nethacked_types::{Coord, ItemClass, BOLT_LIM};

use crate::events::GameEvent;
use crate::peace::alignment_type;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

fn dist2(a: Coord, b: Coord) -> i64 {
    let (dx, dy) = (a.x.abs_diff(b.x) as i64, a.y.abs_diff(b.y) as i64);
    dx * dx + dy * dy
}

impl SimulationWorld {
    /// Whether `mon` is a unicorn and `obj` a gem or a piece of glass thrown
    /// by hand: rocks, gray stones and a sling's shots are attacks.
    // C: part of `thitmonst` (dothrow.c), mondata.h is_unicorn
    pub(super) fn is_gift_to_unicorn(&self, mon: &ActorRecord, obj: &WeaponObj) -> bool {
        let def = self.ruleset.monster_for_actor(mon);
        // likes_gems is M2_JEWELS
        let unicorn = def.is_some_and(|d| d.glyph == 'u' && d.has_flag("jewels"));
        unicorn
            && obj.class == ItemClass::Gem
            && self.material_of(obj.id) != Some(Material::Mineral)
            && !self.uslinging()
    }

    fn material_of(&self, obj: ItemId) -> Option<Material> {
        self.obj_idx(obj).map(|idx| self.oc_material_at(idx))
    }

    /// The unicorn `mon` catches `obj`. Returns whether the object is gone.
    // C: part of `thitmonst` (dothrow.c)
    pub(super) fn unicorn_catches(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // not modelled: a helpless unicorn, whom the gem misses (M5)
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
        // not modelled: mon->mavenge (M7)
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
            // not modelled: check_shop_obj, a gift of a shop's goods (M5)
            self.mpickobj(mon, obj, events);
        }
        if !self.blind() {
            say(events, &Messages::unicorn_gift(&who, gift, self.locale));
        }
        if !self.tele_restrict(mon, events) {
            self.rloc_with_message(mon, events);
        }
        taken
    }

    /// The monster `mon`, no pet, takes `obj`. If the hero does not see it
    /// with her eyes, she loses track of what she knew of `obj`.
    // C: part of `mpickobj` (steal.c), mkobj.c add_to_minv
    /// True when the object merged into a stack the monster carries (and is gone).
    pub fn mpickobj(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        // not modelled: a shop's bill and no_charge, a light source in an engulfer,
        // carry_obj_effects, and u.ustuck, whom she feels (M5)
        if !self.canseemon(&self.arena.actors[mon]) {
            self.unknow_object(obj);
        }
        let item = &mut self.arena.items[obj];
        item.obj.how_lost = match item.obj.how_lost {
            HowLost::Thrown => HowLost::Stolen,
            HowLost::Dropped => HowLost::None,
            other => other,
        };
        for otmp in self.arena.items_carried_by(mon) {
            if self.merged(otmp, obj, events) {
                return true;
            }
        }
        self.arena.items[obj].location = ItemLocation::CarriedBy(mon);
        false
    }

    /// Whether the level keeps `mon` from teleporting, and the line for it.
    // C: teleport.c tele_restrict
    fn tele_restrict(&self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        // not modelled: noteleport_level's demon court and stronghold (M6)
        if self.level.no_teleport && self.canseemon(&self.arena.actors[mon]) {
            let who = self.mon_nam(&self.arena.actors[mon]);
            say(events, &Messages::cannot_teleport_here(&who, self.locale));
        }
        self.level.no_teleport
    }

    /// `rloc(mon, RLOC_MSG)`: the monster goes to a random place, and the hero
    /// is told what she sees of it. What she spots and senses of its leaving
    /// is judged before it goes.
    // C: part of `rloc_to_core` (teleport.c)
    fn rloc_with_message(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let leaving = &self.arena.actors[mon];
        let (from, who) = (leaving.coord, self.mon_nam(leaving));
        let (seen, sensed) = (self.canspotmon(leaving), self.sensemon(leaving));
        let mut moved = Vec::new();
        self.teleport_theft_attacker(mon, &mut moved);
        let to = self.arena.actors[mon].coord;
        if to == from {
            return;
        }
        let here = self.hero_coord();
        // C couldsee, as far as the engine's hero sees
        let fov = nethacked_dungeon::compute_fov(&self.level, here, BOLT_LIM as usize);
        let telemsg = seen && (fov.contains(&to) || sensed);
        if seen && !telemsg {
            say(events, &Messages::teleports_away(&who, self.locale));
        }
        events.extend(moved);
        if !self.canspotmon(&self.arena.actors[mon]) {
            return;
        }
        let who = self.mon_nam(&self.arena.actors[mon]);
        let (du, olddu) = (dist2(to, here), dist2(from, here));
        let place = match du {
            ..=2 => Reappears::NextToYou,
            _ if du <= i64::from(BOLT_LIM * BOLT_LIM) => Reappears::CloseBy,
            _ if du == olddu => Reappears::SameDistance,
            _ if du < olddu => Reappears::CloserToYou,
            _ => Reappears::FartherAway,
        };
        // not modelled: u.ustuck teleports with the hero; what a shopkeeper
        // or a trapped monster does next (M5)
        // C asks couldsee or sensemon of the new place again for the first line;
        // one of them holds for a monster she spots there
        let line = if telemsg {
            Messages::teleports_in_sight(&who, place, self.locale)
        } else {
            Messages::teleports_into_sight(&who, place, self.blind(), self.locale)
        };
        say(events, &line);
    }
}
