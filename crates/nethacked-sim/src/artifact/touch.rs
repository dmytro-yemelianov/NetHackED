//! Who may touch an artifact, or silver (C artifact.c).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::artifacts::*;
use nethacked_data::mondata::{is_covetous, is_mplayer};
use nethacked_data::{ItemKindId as K, Material, WornMask};
use nethacked_i18n::{Messages, SelfTouch, WontBeHeld};
use nethacked_types::{Alignment, ItemClass};

use super::power::Arti;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::peace::alignment_type;

use crate::steed::Dismount;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use nethacked_core::peace::A_NONE;

/// What `touch_artifact` did to the hero.
struct Touch {
    /// She may touch it.
    ok: bool,
    /// C `touch_blasted`: it hurt her.
    blasted: bool,
}

impl SimulationWorld {
    /// C `touch_artifact(obj, mon)` for a monster: whether `mon` may touch
    /// `obj`. It ignores such things as gauntlets, assuming the artifact is
    /// not fooled by such trappings.
    // C: artifact.c touch_artifact
    pub(crate) fn mon_may_touch(&self, obj: ItemId, mon: ActorId) -> bool {
        let Some(oart) = self.arti(obj) else {
            return true;
        };
        let restr = oart.spfx & SPFX_RESTR != 0 && oart.alignment != Alignment::Unaligned;
        let special = self
            .mdat(mon)
            .is_some_and(|d| is_covetous(d) || is_mplayer(d));
        // special monsters trying to take the Amulet, invocation tools or
        // quest item can touch anything except `spec_applies' artifacts
        let badalign = !special && restr && {
            let algn = self.mon_aligntyp(&self.arena.actors[mon]);
            algn == A_NONE || i32::from(algn) != alignment_type(oart.alignment)
        };
        // C's badclass of a self-willed artifact makes no difference: it
        // refuses her with badalign alone, and one of a role is restricted
        let badclass = !special && self.of_another_role(&oart);
        !(badalign || self.bane_applies(&oart, mon) || badclass)
    }

    /// C's `badclass` for a monster: a self-willed artifact made for a role,
    /// but Excalibur.
    // C: artifact.c touch_artifact
    fn of_another_role(&self, oart: &Arti) -> bool {
        let def = &self.ruleset.artifacts[oart.m];
        oart.spfx & SPFX_INTEL != 0 && def.role.is_some() && def.id != "ART_EXCALIBUR"
    }

    /// C `touch_artifact(obj, &youmonst)`: the hero tries to touch (pick up or
    /// wield) an artifact; whether it lets her. It may blast her.
    // C: artifact.c touch_artifact
    pub(crate) fn touch_artifact(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        self.touch_as_hero(obj, events).ok
    }

    /// `touch_artifact` for the hero, and whether it dished out damage.
    // C: artifact.c touch_artifact
    fn touch_as_hero(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Touch {
        let (mut ok, mut blasted) = (true, false);
        let Some(oart) = self.arti(obj) else {
            return Touch { ok, blasted };
        };
        // all quest artifacts are self-willed
        let self_willed = oart.spfx & SPFX_INTEL != 0;
        let badclass = self_willed && !self.made_for_her(&oart);
        let badalign = (oart.spfx & SPFX_RESTR != 0
            && oart.alignment != Alignment::Unaligned
            && (oart.alignment != self.hero_alignment() || self.alignment_record < 0))
            // weapons which attack specific categories of monsters are bad
            // for them even if their alignments happen to match
            || self.bane_applies(&oart, self.player_id);
        if ((badclass || badalign) && self_willed) || (badalign && self.rn2(4) == 0) {
            self.blast(obj, self_willed, events);
            blasted = true;
            if self.ending.game.is_some() {
                return Touch { ok: false, blasted }; // C's done() does not return
            }
        }
        // can pick it up unless you're totally non-synch'd with the artifact
        if badclass && badalign && self_willed {
            let how = match self.invent().contains(&obj) {
                false => WontBeHeld::Evades,
                true => WontBeHeld::BeyondControl,
            };
            let name = self.tobjnam_observe(obj, Some(how.verb(self.locale)));
            say(events, &Messages::will_not_be_held(&name, how, self.locale));
            ok = false;
        }
        Touch { ok, blasted }
    }

    /// Neither the role nor the race of the artifact is another than hers.
    // C: artifact.c touch_artifact
    fn made_for_her(&self, oart: &Arti) -> bool {
        let def = &self.ruleset.artifacts[oart.m];
        let race = artifact_marks(&def.id).and_then(|(_, _, race)| race);
        let role = self.arti_role(def);
        role.is_none_or(|r| artifact_role_matches(r, self.role_name()))
            && race.is_none_or(|r| {
                let race = self.ruleset.monster(r).and_then(|m| m.m2_race);
                race == Some(self.hero_race)
            })
    }

    /// "You are blasted by the Heart of Ahriman's power!"
    // C: artifact.c touch_artifact
    fn blast(&mut self, obj: ItemId, self_willed: bool, events: &mut Vec<GameEvent>) {
        let name = self.the_xname_observe(obj);
        say(events, &Messages::blasted_by(&name, self.locale));
        let dice = if self.antimagic() { 2 } else { 4 };
        let mut dmg = self.d(dice, if self_willed { 10 } else { 4 }) as i32;
        // add half (maybe quarter) of the usual silver damage bonus
        if self.material(obj) == Material::Silver && self.hate_silver() {
            let tmp = self.rnd(10) as i32;
            dmg += maybe_half_phys(tmp, self.half_physical_damage());
        }
        let what = (self.arti(obj))
            .map(|a| self.artiname(&self.ruleset.artifacts[a.m]))
            .unwrap_or_default();
        // magic damage, not physical
        self.losehp(dmg, Killer::by(format!("touching {what}")), events);
        self.exercise(Attr::Wis, false, events);
    }

    /// C `retouch_object(objp, loseit)`: the hero wields, applies or invokes a
    /// carried item, or has undergone a transformation (alignment change,
    /// lycanthropy, polymorph) which might affect item access. Whether she can
    /// handle it; if not it comes off, and with `loseit` falls. `objp` is
    /// `None` when she has it no more.
    // C: artifact.c retouch_object
    pub(crate) fn retouch_object(
        &mut self,
        objp: &mut Option<ItemId>,
        loseit: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(obj) = *objp else {
            return true;
        };
        // allow hero in silver-hating form to try to perform invocation ritual
        let here = self.hero_coord();
        if self.otyp(obj) == Some(K::BELL_OF_OPENING)
            && self.invocation_pos(here)
            && self.stairway_at(here).is_none()
        {
            return true;
        }
        let touch = self.touch_as_hero(obj, events);
        if touch.ok && !self.cannot_handle(obj, touch.blasted, events) {
            return true;
        }
        if self.ending.game.is_some() {
            return false; // it killed her
        }
        // removing a worn item might result in loss of levitation, dropping
        // the hero onto a polymorph trap or into water or lava and
        // potentially dropping or destroying the item
        if self.worn.owornmask(obj).bits() != 0 {
            self.remove_worn_item(obj, false, events);
            if !self.invent().contains(&obj) {
                *objp = None;
            }
        }
        if loseit && objp.is_some() {
            self.let_it_fall(obj, events);
            *objp = None; // no longer in inventory
        }
        false
    }

    /// The part of `retouch_object` for silver and what is made against her:
    /// whether it burns her, which it does once (`blasted` before).
    // C: artifact.c retouch_object
    fn cannot_handle(&mut self, obj: ItemId, blasted: bool, events: &mut Vec<GameEvent>) -> bool {
        let ag = self.material(obj) == Material::Silver && self.hate_silver();
        let oart = self.arti(obj);
        let bane = oart.is_some_and(|a| self.bane_applies(&a, self.player_id));
        // nothing else to do if hero can successfully handle this object
        if !ag && !bane {
            return false;
        }
        // hero can't handle this object, but didn't get touch_artifact()'s
        // "<obj> evades your grasp|control" message; give an alternate one
        let name = self.yname_observe(obj);
        let worn = self.worn.owornmask(obj).bits() != 0;
        say(events, &Messages::cannot_handle(&name, worn, self.locale));
        if blasted {
            return true;
        }
        // 'obj' is silver; for rings and wands it ended up that way due to
        // randomization at start of game
        let what = match self.arena.items[obj].class {
            ItemClass::Ring if ag && oart.is_none() && !bane => "a silver ring".into(),
            ItemClass::Wand if ag && oart.is_none() && !bane => "a silver wand".into(),
            _ => self.killer_xname_observe(obj),
        };
        // damage is somewhat arbitrary; half the usual 1d20 physical for
        // silver, 1d10 magical for <foo>bane, potentially both
        let mut dmg = 0;
        if ag {
            let tmp = self.rnd(10) as i32;
            dmg += maybe_half_phys(tmp, self.half_physical_damage());
        }
        if bane {
            dmg += self.rnd(10) as i32;
        }
        self.losehp(dmg, Killer::by(format!("handling {what}")), events);
        self.exercise(Attr::Con, false, events);
        true
    }

    /// The end of `retouch_object`: she drops what she cannot handle.
    // C: artifact.c retouch_object
    fn let_it_fall(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.levitation() {
            self.freeinv(obj, events);
            self.hitfloor(obj, true, events);
            return;
        }
        // dropx gives a message if a dropped item lands on an altar; we
        // provide one for other terrain
        if !self.on_altar() {
            let name = self.tobjnam_observe(obj, Some(Messages::fall_verb(self.locale)));
            let surface = self.surface(self.hero_coord());
            say(events, &Messages::falls_to(&name, surface, self.locale));
        }
        self.dropx(obj, events);
    }

    /// C `untouchable(obj, drop_untouchable)`: an item which is worn or
    /// wielded, or an artifact which conveys something via being carried or
    /// whose power is on, undergoes a touch test. Whether it failed.
    // C: artifact.c untouchable
    fn untouchable(&mut self, obj: ItemId, drop: bool, events: &mut Vec<GameEvent>) -> bool {
        let aside = match self.worn.twoweap {
            true => WornMask::W_QUIVER | WornMask::W_BALL,
            false => WornMask::W_QUIVER | WornMask::W_BALL | WornMask::W_SWAPWEP,
        };
        // some items in use don't have any wornmask setting
        let item = &self.arena.items[obj];
        let in_use = item.class == ItemClass::Tool
            && (item.obj.lamplit
                || self.leash_in_use(obj)
                || (self.otyp(obj).is_some_and(crate::identify::is_container)
                    && self.has_contents(obj)));
        let beingworn = self.worn.owornmask(obj).bits() & !aside.bits() != 0 || in_use;
        let (mut carryeffect, mut invoked) = (false, false);
        if let Some(art) = self.arti(obj) {
            carryeffect = art.cary != nethacked_types::DamageType::Phys || art.cspfx != 0;
            invoked = (self.inv_prop(art.m))
                .is_some_and(|p| self.uprop(p).extrinsic & WornMask::W_ARTI.bits() != 0);
        }
        if !(beingworn || carryeffect || invoked) {
            return false;
        }
        let mut objp = Some(obj);
        if self.retouch_object(&mut objp, drop, events) {
            return false;
        }
        // if it was dropped, its carried effect was turned off; its power is
        // turned off here if it is still carried
        if let Some(obj) = objp.filter(|_| invoked) {
            self.arti_invoke(obj, events); // reverse #invoke
        }
        true
    }

    /// C `retouch_equipment(dropflag)`: all items in use are checked for
    /// touchability. `dropflag`: 0 does not drop them, 1 drops all, 2 drops
    /// the weapon.
    // C: artifact.c retouch_equipment
    pub(crate) fn retouch_equipment(&mut self, dropflag: i32, events: &mut Vec<GameEvent>) {
        // C counts its `nesting`: a helm of opposite alignment that comes off
        // calls it again. The outer call has marked an item then.
        let here = self.arena.items_at_floor(self.hero_coord());
        let marked = |id: &ItemId| self.arena.items[*id].obj.bypass;
        let nested = self.zapping.bypasses && (self.invent().iter().chain(&here)).any(marked);
        if !nested {
            self.clear_bypasses(events); // init upon initial entry
        }
        let had_gloves = self.worn.uarmg.is_some();
        let rings = |w: &Self| w.worn.uleft.iter().count() + w.worn.uright.iter().count();
        let had_rings = rings(self);
        // check secondary weapon first, before possibly unwielding primary
        let second = self.uswapwep().filter(|_| self.worn.twoweap);
        for weapon in [second, self.uwep()].into_iter().flatten() {
            self.bypass_obj(weapon, events); // so loop below won't process it again
            self.untouchable(weapon, dropflag > 0, events);
        }
        // in case someone is daft enough to add artifact or silver saddle
        let saddle = (self.usteed()).and_then(|m| self.which_armor(m, WornMask::W_SADDLE));
        if let Some(saddle) = saddle {
            if self.untouchable(saddle, false, events) {
                self.dismount_steed(Dismount::Thrown, events);
            }
        }
        // loss of levitation might cause hero to lose inventory items, so the
        // traversal rescans the whole invent each time
        while let Some(obj) =
            (self.invent().into_iter()).find(|id| !self.arena.items[*id].obj.bypass)
        {
            self.bypass_obj(obj, events); // C nxt_unbypassed_obj
            self.untouchable(obj, dropflag == 1, events);
        }
        if let Some(uarmg) = self.worn.uarmg.filter(|_| had_rings != rings(self)) {
            if self.is_cursed(uarmg) {
                self.uncurse(uarmg); // temporary? hack for ring removal plausibility
            }
        }
        if had_gloves && self.worn.uarmg.is_none() {
            self.selftouch(SelfTouch::GlovesLost, events);
        }
        if !nested {
            self.clear_bypasses(events); // reset upon final exit
        }
    }
}
