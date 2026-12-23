//! The shopkeeper (card S1, C shk.c): where he lives, his moods and the helpers his lines
//! share. The hero's entering and leaving are in `keeper/enter.rs`, his moves in
//! `keeper/moves.rs`, his talk in `keeper/talk.rs`.

mod enter;
mod moves;
mod talk;

use nethacked_arena::{ActorId, DLevel};
use nethacked_core::{adjalign, alignlim};
use nethacked_data::monster_tables::SHTYPES;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_dungeon::room::{rtype::SHOPBASE, ROOMOFFSET};
use nethacked_i18n::monnam::pronoun_gender;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Coord};

use super::query::ANY_SHOP;
use super::{cstr, on_level};
use crate::events::GameEvent;
use crate::mtravel::{migr, RLOC_NOMSG};
use crate::peace::alignment_type;
use crate::world::{say, SimulationWorld};

/// C `svr.rooms[shoproom - ROOMOFFSET]`: the index of a shop's room.
fn room_index(shoproom: i8) -> usize {
    usize::from((shoproom as u8).wrapping_sub(ROOMOFFSET))
}

/// C's pronouns of a monster: `noit_mhis`, `noit_mhe` and `noit_mhim`.
#[derive(Clone, Copy)]
pub(super) enum Pronoun {
    His,
    He,
    Him,
}

impl SimulationWorld {
    /// C `muteshk(shkp)` (shk.c:58): helpless, or a voice no better than an animal's.
    // C: shk.c muteshk
    pub(crate) fn muteshk(&self, shkp: ActorId) -> bool {
        self.mon_helpless(shkp) || self.mdat(shkp).is_some_and(|d| d.msound.is_animal_noise())
    }

    /// C `svp.plname`: the hero's name.
    pub(super) fn plname(&self) -> String {
        self.arena.actors[self.player_id].name.clone()
    }

    /// C `noit_mhis(mon)` and its kin: the pronoun of `mon` as if it were seen.
    pub(super) fn noit_pronoun(&self, mon: ActorId, which: Pronoun) -> &'static str {
        let sex = pronoun_gender(&self.monster_view(mon), true);
        match which {
            Pronoun::His => sex.his(self.locale),
            Pronoun::He => sex.he(self.locale),
            Pronoun::Him => sex.him(self.locale),
        }
    }

    /// C `shtypes[rt - SHOPBASE].name`: what the shop of type `rt` is called.
    pub(super) fn shtype_name(rt: i32) -> &'static str {
        let ix = usize::try_from(rt - i32::from(SHOPBASE)).ok();
        ix.and_then(|i| SHTYPES.get(i)).map_or("", |s| s.name)
    }

    /// C `Hello(shkp)` of a shopkeeper (role.c:2120).
    pub(super) fn shk_hello(&self, shkp: Option<ActorId>) -> &'static str {
        let is_shk = shkp.and_then(|m| self.mdat(m)).and_then(|d| d.id) == Some(M::SHOPKEEPER);
        Messages::shk_hello(&self.role_name, is_shk, self.locale)
    }

    /// C `adjalign(sgn)` of the hero's alignment, which a Rogue skips (shk.c:715, 1404).
    fn shk_adjalign(&mut self, toward: bool) {
        if self.role_named("Rogue") {
            return;
        }
        let sgn = alignment_type(self.hero_alignment()).signum();
        let lim = alignlim(self.scheduler.turn);
        let n = if toward { sgn } else { -sgn };
        self.alignment_record = adjalign(self.alignment_record, n, lim);
    }

    /// C `set_residency(shkp, zero_out)`: the shopkeeper is (or with `zero_out` is no
    /// longer) his shop's resident, when the shop is on the hero's level.
    // C: shk.c set_residency
    pub fn set_residency(&mut self, shkp: ActorId, zero_out: bool) {
        let Some(e) = self.eshk(shkp) else {
            return;
        };
        if on_level(&e.shoplevel, &self.u_uz()) {
            let idx = room_index(e.shoproom);
            if let Some(room) = self.svr_room_mut(idx) {
                room.resident = (!zero_out).then_some(shkp);
            }
        }
    }

    /// C `replshk(mtmp, mtmp2)`: `mtmp2` replaces `mtmp` as his shop's resident.
    /// C's `bill_p = &bill[0]` is `bill_left` cleared: the engine's bill is a Vec.
    // C: shk.c replshk
    pub fn replshk(&mut self, mtmp: ActorId, mtmp2: ActorId) {
        let Some(idx) = self.eshk(mtmp2).map(|e| room_index(e.shoproom)) else {
            return;
        };
        if let Some(room) = self.svr_room_mut(idx) {
            room.resident = Some(mtmp2);
        }
        let shoproom = self.eshk(mtmp).map(|e| e.shoproom as u8);
        if self.inhishop(mtmp) && Some(self.hero_rooms.ushops[0]) == shoproom {
            if let Some(e) = self.arena.actors[mtmp2].mon.eshk.as_deref_mut() {
                e.bill_left = false;
            }
        }
    }

    /// C `restshk(shkp, ghostly)`: a shopkeeper restored with his level; one of a bones
    /// level keeps his shop there and forgives a customer who is not the hero.
    /// C's `bill_p`, a pointer, points again at `bill[0]` unless it is -1000: the
    /// engine's bill is a Vec, so `bill_left` comes back as it was saved.
    // C: shk.c restshk
    pub fn restshk(&mut self, shkp: ActorId, ghostly: bool) {
        if self.depth == 0 || !ghostly {
            return;
        }
        let (uz, plname) = (self.u_uz(), self.plname());
        let angry = !self.arena.actors[shkp].is_peaceful;
        let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() else {
            return;
        };
        eshkp.shoplevel = uz;
        // C strncmpi(eshkp->customer, svp.plname, PL_NSIZ)
        if angry && !eshkp.customer.eq_ignore_ascii_case(&plname) {
            self.pacify_shk(shkp, true);
        }
    }

    /// C `shkgone(mtmp)`: a shopkeeper who died or left for good: his shop has no
    /// resident, its objects are free, and the hero is no longer in his shop.
    // C: shk.c shkgone
    pub fn shkgone(&mut self, mtmp: ActorId) {
        let Some(e) = self.eshk(mtmp) else {
            return;
        };
        let (shoplevel, shoproom) = (e.shoplevel, e.shoproom);
        if !on_level(&shoplevel, &self.u_uz()) {
            return;
        }
        self.discard_damage_owned_by(mtmp);
        let idx = room_index(shoproom);
        let Some(sroom) = self.svr_room_mut(idx) else {
            return;
        };
        sroom.resident = None;
        let (lx, hx, ly, hy) = (sroom.x1 + 1, sroom.x2 - 1, sroom.y1 + 1, sroom.y2 - 1);
        if self.search_special(ANY_SHOP).is_none() {
            self.level.flags.has_shop = false;
        }
        // items on shop floor revert to ordinary objects
        for sx in lx..=hx {
            for sy in ly..=hy {
                for otmp in self.arena.items_at_floor(Coord::new_unchecked(sx, sy)) {
                    self.arena.items[otmp].obj.no_charge = false;
                }
            }
        }
        // Make sure bill is set only when the dead shk is the resident shk.
        let shops = cstr(&self.hero_rooms.ushops).to_vec();
        if shops.contains(&(shoproom as u8)) {
            // setpaid says nothing; the engine's caller has no line to give it
            self.setpaid(mtmp, &mut Vec::new());
            // C eshk->bill_p = (struct bill_x *) 0: no bill, so no bill left behind
            if let Some(e) = self.arena.actors[mtmp].mon.eshk.as_deref_mut() {
                e.bill_left = false;
            }
            self.remove_ushop(shoproom as u8);
        }
    }

    /// C `remove_ushop(shoproom)`: one shop leaves the list of the shops
    /// the hero is in.
    // C: shk.c remove_ushop
    fn remove_ushop(&mut self, shoproom: u8) {
        let ushops = &mut self.hero_rooms.ushops;
        if let Some(p) = cstr(ushops).iter().position(|&c| c == shoproom) {
            ushops.copy_within(p + 1.., p);
            ushops[4] = 0;
        }
    }

    /// C `home_shk(shkp, killkops)`: the shopkeeper goes back to his post; with
    /// `killkops` the Kops and the watch stand down.
    // C: shk.c home_shk
    pub(crate) fn home_shk(&mut self, shkp: ActorId, killkops: bool, events: &mut Vec<GameEvent>) {
        let Some(post) = self.eshk(shkp).map(|e| e.shk) else {
            return;
        };
        let at = Coord::new_unchecked(post.x.max(0) as usize, post.y.max(0) as usize);
        self.mnearto(shkp, at, true, RLOC_NOMSG, events);
        self.level.flags.has_shop = true;
        if killkops {
            self.kops_gone(true, events);
            self.pacify_guards();
        }
        self.after_shk_move(shkp, events);
    }

    /// C `pacify_shk(shkp, clear_surcharge)`: the shopkeeper is no longer angry; with
    /// `clear_surcharge` his prices drop back.
    // C: shk.c pacify_shk
    pub fn pacify_shk(&mut self, shkp: ActorId, clear_surcharge: bool) {
        self.arena.actors[shkp].is_peaceful = true;
        let Some(eshk) = self.arena.actors[shkp].mon.eshk.as_deref_mut() else {
            return;
        };
        if clear_surcharge && eshk.surcharge {
            eshk.surcharge = false;
            for bp in &mut eshk.bill {
                let reduction = (bp.price + 3) / 4;
                bp.price -= reduction;
            }
        }
    }

    /// C `rouse_shk(shkp, verbosely)`: a sleeping or paralyzed shopkeeper wakes.
    // C: shk.c rouse_shk
    pub(crate) fn rouse_shk(
        &mut self,
        shkp: ActorId,
        verbosely: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.mon_helpless(shkp) {
            return;
        }
        // greed induced recovery...
        if verbosely && self.canspotmon(&self.arena.actors[shkp]) {
            let asleep = self.arena.actors[shkp].mon.msleeping;
            let shk = self.shknam_cap(shkp);
            say(events, &Messages::shk_rouses(&shk, asleep, self.locale));
        }
        let m = &mut self.arena.actors[shkp].mon;
        m.msleeping = false;
        m.mfrozen = 0;
        m.mcanmove = true;
    }

    /// C `make_happy_shk(shkp, silentkops)`: the shopkeeper is paid off: pacified, back
    /// to his shop (or gone to it), and the Kops leave once no keeper is angry.
    // not modelled: the livelog and the conduct of C (M8)
    // C: shk.c make_happy_shk
    pub fn make_happy_shk(&mut self, shkp: ActorId, silentkops: bool, events: &mut Vec<GameEvent>) {
        let wasmad = !self.arena.actors[shkp].is_peaceful;
        self.pacify_shk(shkp, false);
        if let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
            eshkp.following = false;
            eshkp.robbed = 0;
        }
        self.shk_adjalign(true);
        if !self.inhishop(shkp) {
            self.happy_shk_goes_home(shkp, events);
        } else if wasmad {
            let shk = self.shknam_cap(shkp);
            say(events, &Messages::shk_calms_down(&shk, self.locale));
        }
        self.make_happy_shoppers(silentkops, events);
    }

    /// The end of C `make_happy_shk` of a keeper out of his shop: home on his level,
    /// else away to it.
    // C: shk.c make_happy_shk
    fn happy_shk_goes_home(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        let mut vanished = self.canseemon(&self.arena.actors[shkp]);
        let shk_nam = self.shkname(shkp);
        let Some(e) = self.eshk(shkp) else {
            return;
        };
        let (shoplevel, shd) = (e.shoplevel, e.shd);
        if on_level(&shoplevel, &self.u_uz()) {
            self.home_shk(shkp, false, events);
            // didn't disappear if shk can still be seen
            if self.canspotmon(&self.arena.actors[shkp]) {
                let (shk, his) = (self.shknam_cap(shkp), self.noit_pronoun(shkp, Pronoun::His));
                say(
                    events,
                    &Messages::shk_returns_to_shop(&shk, his, self.locale),
                );
                vanished = false;
            }
        } else {
            // if sensed, does disappear regardless whether seen
            if self.sensemon(&self.arena.actors[shkp]) {
                vanished = true;
            }
            // can't act as porter for the Amulet, even if shk happens to be going farther
            // down rather than up
            self.mdrop_special_objs(shkp, events);
            // arrive near shop's door
            let cc = Coord::new_unchecked(shd.x.max(0) as usize, shd.y.max(0) as usize);
            if let Some(to) = self.level_key(shoplevel) {
                self.migrate_to_level(shkp, to, migr::APPROX_XY, Some(cc));
            }
            if let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
                // we can't kill kops now, since they're on another level
                eshkp.dismiss_kops = true;
            }
        }
        if vanished {
            say(
                events,
                &Messages::shk_satisfied_disappears(&shk_nam, self.locale),
            );
        }
    }

    /// C `ledger_no(lev)` as the engine keys a level: the hero's or a kept one whose
    /// branch is `lev.dnum` (the engine's `dnum` is its `BranchId`'s place).
    fn level_key(&self, lev: DLevel) -> Option<(BranchId, usize)> {
        let here = (self.current_branch, self.depth);
        let kept = self.stored_levels.iter().map(|(k, _)| *k);
        std::iter::once(here)
            .chain(kept)
            .find(|(b, d)| *b as i16 == lev.dnum && *d as i16 == lev.dlevel)
    }

    /// C `make_happy_shoppers(silentkops)`: once no shopkeeper is angry, the Kops vanish
    /// and the watch calms down.
    // C: shk.c make_happy_shoppers
    pub fn make_happy_shoppers(&mut self, silentkops: bool, events: &mut Vec<GameEvent>) {
        if !self.angry_shk_exists() {
            self.kops_gone(silentkops, events);
            self.pacify_guards();
        }
    }

    /// C `make_angry_shk(shkp, ox, oy)`: what the hero owes is now robbery, and the
    /// shopkeeper comes after her.
    // C: shk.c make_angry_shk
    pub fn make_angry_shk(&mut self, shkp: ActorId, _at: Coord, events: &mut Vec<GameEvent>) {
        let Some(e) = self.eshk(shkp) else {
            return;
        };
        // all pending shop transactions are now "past due"
        if e.billct() != 0 || e.debit != 0 || e.loan != 0 || e.credit != 0 {
            let owed = self.addupbill(shkp);
            if let Some(eshkp) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
                eshkp.robbed += owed + eshkp.debit + eshkp.loan;
                eshkp.robbed -= eshkp.credit;
                if eshkp.robbed < 0 {
                    eshkp.robbed = 0;
                }
            }
            // billct, debit, loan and credit will be cleared by setpaid
            self.setpaid(shkp, events);
        }
        let was_angry = !self.arena.actors[shkp].is_peaceful;
        let shk = self.shknam_cap(shkp);
        say(
            events,
            &Messages::shk_gets_angry(&shk, was_angry, self.locale),
        );
        self.hot_pursuit(shkp, events);
    }
}
