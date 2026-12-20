//! C's `afternmv` of a theft (steal.c:147-208): the armor the charmed hero
//! took off over turns goes to the thief (`stealarm`), or stays with the
//! hero when the thief died meanwhile (`unstolenarm`).

use nethacked_arena::ItemId;
use nethacked_data::DamageType;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::monmove::resist::dmgtype;
use crate::mtravel::RLOC_MSG;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The carried object whose `o_id` is C's `stealoid`.
    fn stolen_armor(&self) -> Option<ItemId> {
        let oid = self.attack.stealoid;
        let mut pack = self.invent().into_iter();
        pack.find(|o| self.arena.items[*o].obj.o_id == oid)
    }

    /// C `unstolenarm()`: the thief died while the hero took the armor off;
    /// "You finish taking off your <armor>." if she still has it.
    // C: steal.c unstolenarm
    pub(crate) fn unstolenarm(&mut self, events: &mut Vec<GameEvent>) {
        // find the object before clearing stealoid
        let obj = self.stolen_armor();
        self.attack.stealoid = 0;
        if let Some(obj) = obj {
            let what = self.armor_simple_name(obj);
            say(events, &Messages::finish_taking_off(what, self.locale));
        }
    }

    /// C `stealarm()`: the armor is off; the thief, if she is still next to
    /// the hero and still steals, takes it, flees and teleports.
    // C: steal.c stealarm
    pub(crate) fn stealarm(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(obj) = self.invent().first().copied() {
            if let Some(shkp) = self.any_shopkeeper() {
                self.subfrombill(obj, shkp, events);
            }
        }
        let (oid, mid) = (self.attack.stealoid, self.attack.stealmid);
        if oid != 0 && mid != 0 {
            if let Some(otmp) = self.stolen_armor() {
                let mut fmon = self.fmon().into_iter();
                if let Some(mtmp) = fmon.find(|m| self.arena.actors[*m].mon.m_id == mid) {
                    self.stealarm_takes(mtmp, otmp, events);
                }
            }
        }
        // botm: in case only one has been reset so far
        (self.attack.stealoid, self.attack.stealmid) = (0, 0);
    }

    /// steal.c:177-200: the thief `mtmp` takes `otmp` unless she died (C
    /// `impossible`), lost her steal attack or is not next to the hero.
    fn stealarm_takes(
        &mut self,
        mtmp: nethacked_arena::ActorId,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mtmp];
        if m.hp == 0 {
            return; // C impossible("stealarm(): dead monster stealing")
        }
        let steals = self
            .mdat(mtmp)
            .is_some_and(|d| dmgtype(d, DamageType::StealItem));
        if !steals || dist2(m.coord, self.hero_coord()) > 2 {
            return;
        }
        if self.is_unpaid(otmp) {
            self.off_the_bill(otmp); // subfrombill(otmp, shop_keeper(*u.ushops))
        }
        self.freeinv(otmp);
        let who = monnam_cap(&self.monster_view(mtmp), self.locale);
        let what = self.doname_observe(otmp);
        say(events, &Messages::steals_obj(&who, &what, self.locale));
        events.push(GameEvent::ItemStolen {
            actor: mtmp,
            item: otmp,
        });
        self.mpickobj(mtmp, otmp, events);
        // Implies seduction, "you gladly hand over ..." so no mavenge
        self.monflee(mtmp, 0, false, false, events);
        if !self.tele_restrict(mtmp, events) {
            self.rloc(mtmp, RLOC_MSG, events);
        }
    }
}
