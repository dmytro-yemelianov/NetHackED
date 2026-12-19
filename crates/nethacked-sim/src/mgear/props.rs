//! The properties a monster's gear or a spell gives it (C worn.c).

use nethacked_arena::{ActorId, ItemId, MSpeed};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `res_to_mr(r)`: the `MR_*` bit of a resistance, 0 of any other property.
// C: prop.h res_to_mr
pub(super) fn res_to_mr(prop: Prop) -> u16 {
    let r = prop as u16;
    if (Prop::FireRes as u16..=Prop::StoneRes as u16).contains(&r) {
        1 << (r - 1)
    } else {
        0
    }
}

impl SimulationWorld {
    /// C `mon_set_minvis(mon, cursed_potion)`: `mon` is invisible, for good;
    /// a cursed potion makes it visible again.
    // C: worn.c mon_set_minvis
    pub fn mon_set_minvis(&mut self, mon: ActorId, cursed_potion: bool) {
        let m = &mut self.arena.actors[mon].mon;
        m.perminvis = !cursed_potion;
        if !m.invis_blkd {
            m.minvis = m.perminvis;
            // newsym, the map is drawn every step
            if self.arena.actors[mon].mon.wormno != 0 {
                self.see_wsegs(mon); // and any tail too
            }
        }
    }

    /// C `mon_adjust_speed(mon, adjust, obj)`: `mon` is faster (`adjust` > 0),
    /// slower (< 0) or back at the speed its boots give (0); -3 is
    /// petrification, -4 green slime. `obj` becomes known if the change shows.
    // C: worn.c mon_adjust_speed
    pub fn mon_adjust_speed(
        &mut self,
        mon: ActorId,
        adjust: i32,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let mut give_msg = !self.in_mklev;
        let mut petrify = false;
        let m = &self.arena.actors[mon].mon;
        let (oldspeed, perm) = (m.mspeed, m.permspeed);
        let slowed = if perm == MSpeed::Fast {
            MSpeed::Normal
        } else {
            perm
        };
        let permspeed = match adjust {
            2 => {
                give_msg = false; // special-case monster creation
                MSpeed::Fast
            }
            1 if perm == MSpeed::Slow => MSpeed::Normal,
            1 => MSpeed::Fast,
            -1 if perm == MSpeed::Fast => MSpeed::Normal,
            -1 => MSpeed::Slow,
            -2 => {
                give_msg = false; // (not currently used)
                MSpeed::Slow
            }
            -3 => {
                // take away intrinsic speed but don't reduce normal speed
                petrify = true;
                slowed
            }
            -4 => {
                give_msg = false;
                slowed
            }
            _ => perm, // just check for worn speed boots
        };
        let boots = self.minvent(mon).into_iter().any(|otmp| {
            self.arena.items[otmp].obj.owornmask != 0 && self.oc_oprop(otmp) == Some(Prop::Fast)
        });
        let m = &mut self.arena.actors[mon].mon;
        m.permspeed = permspeed;
        m.mspeed = if boots { MSpeed::Fast } else { permspeed };
        // no message if monster is immobile (temp or perm) or unseen
        if give_msg && (m.mspeed != oldspeed || petrify) && !(m.mfrozen != 0 || m.msleeping) {
            self.mon_speed_line(mon, adjust, oldspeed, obj, events);
        }
    }

    /// The line of a change of speed, for a monster that moves and is seen.
    // C: part of mon_adjust_speed (worn.c)
    fn mon_speed_line(
        &mut self,
        mon: ActorId,
        adjust: i32,
        oldspeed: MSpeed,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        let mmove = self
            .ruleset
            .monster_for_actor(m)
            .map_or(m.speed, |d| d.speed);
        if mmove == 0 || !self.canseemon(m) {
            return;
        }
        let mspeed = m.mon.mspeed;
        let view = self.monster_view(mon);
        let line = if adjust == -3 {
            // even if fast movement rate retained via worn speed boots
            Messages::mon_is_slowing_down(&view, self.locale)
        } else {
            // fast to slow (skipping intermediate state) or vice versa
            let much = matches!(
                (mspeed, oldspeed),
                (MSpeed::Fast, MSpeed::Slow) | (MSpeed::Slow, MSpeed::Fast)
            );
            let faster = adjust > 0 || mspeed == MSpeed::Fast;
            Messages::mon_changes_speed(&view, faster, much, self.locale)
        };
        say(events, &line);
        // might discover an object if we see the speed change happen
        if let Some(obj) = obj {
            self.learnwand(obj);
        }
    }

    /// C `altprop(o)`: the second property an alchemy smock confers.
    // C: worn.c altprop
    fn altprop(&self, obj: ItemId) -> Option<Prop> {
        if self.otyp(obj) != Some(K::ALCHEMY_SMOCK) {
            return None;
        }
        Some(match self.oc_oprop(obj) {
            Some(Prop::PoisonRes) => Prop::AcidRes,
            _ => Prop::PoisonRes,
        })
    }

    /// C `update_mon_extrinsics(mon, obj, on, silently)`: what `obj`, just put
    /// on or taken off, gives `mon` or takes away.
    // C: worn.c update_mon_extrinsics
    pub fn update_mon_extrinsics(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        on: bool,
        silently: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // worn alchemy smock/apron confers both poison resistance and acid
        // resistance to the hero so do likewise for monster who wears one
        let which = self.oc_oprop(obj);
        for prop in [which, self.altprop(obj).filter(|alt| Some(*alt) != which)] {
            match prop {
                None => {}
                Some(Prop::Invis) => {
                    let m = &mut self.arena.actors[mon].mon;
                    m.minvis = if on { !m.invis_blkd } else { m.perminvis };
                }
                Some(Prop::Fast) => {
                    let save_in_mklev = self.in_mklev;
                    self.in_mklev |= silently;
                    self.mon_adjust_speed(mon, 0, Some(obj), events);
                    self.in_mklev = save_in_mklev;
                }
                // Antimagic, Reflecting and Protection are handled elsewhere;
                // C names more that have no effect for monsters, or should have
                // one but do not: `res_to_mr` of each is 0.
                Some(prop) if on => {
                    self.arena.actors[mon].mon.mextrinsics.0 |= res_to_mr(prop);
                }
                Some(prop) => {
                    if !self.worn_elsewhere(mon, obj, prop) {
                        self.arena.actors[mon].mon.mextrinsics.0 &= !res_to_mr(prop);
                    }
                }
            }
        }
        // maybe_blocks: monsters don't wield armor, so a blanket worn-mask
        // value will do. C: w_blocks(obj, ~0L) == INVIS
        if self.otyp(obj) == Some(K::MUMMY_WRAPPING) {
            let m = &mut self.arena.actors[mon].mon;
            m.invis_blkd = on;
            m.minvis = !on && m.perminvis;
        }
        // not modelled: dismount_steed of u.usteed whose saddle goes (M7);
        // newsym, the map is drawn every step
    }

    /// Whether `mon` wears something else than `obj` that confers `which`.
    // C: part of update_mon_extrinsics (worn.c)
    fn worn_elsewhere(&self, mon: ActorId, obj: ItemId, which: Prop) -> bool {
        self.minvent(mon).into_iter().any(|otmp| {
            otmp != obj
                && self.arena.items[otmp].obj.owornmask != 0
                && (self.oc_oprop(otmp) == Some(which) || self.altprop(otmp) == Some(which))
        })
    }

    /// C `Resists_Elem(mon, propindx)` of a monster: `prop` is one of the
    /// eight resistances that have a `MR_*` bit.
    // C: mondata.c Resists_Elem
    pub fn mon_resists_elem(&self, mon: ActorId, prop: Prop) -> bool {
        let m = &self.arena.actors[mon];
        let data = self.ruleset.monster_for_actor(m);
        // C: mon_resistancebits(mon)
        let bits = data.map_or(0, |d| d.resists.0) | m.mon.mextrinsics.0 | m.mon.mintrinsics.0;
        if bits & res_to_mr(prop) != 0 {
            return true;
        }
        // not modelled: defends and defends_when_carried, what an artifact
        // gives its bearer (M7)
        let slotmask = WornMask::W_ARMOR | WornMask::W_ACCESSORY | WornMask::W_WEP;
        self.minvent(mon).into_iter().any(|o| {
            let worn = self.arena.items[o].obj.owornmask;
            let smock = worn & WornMask::W_ARMC.bits() != 0 && self.altprop(o).is_some();
            (worn & slotmask.bits() != 0 && self.oc_oprop(o) == Some(prop))
                || (smock && matches!(prop, Prop::PoisonRes | Prop::AcidRes))
        })
    }
}
