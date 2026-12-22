//! What a trap throws and whom it hits, a booby-trapped door or tin, and the
//! corpse of a cockatrice in a hand (C trap.c `t_missile`, `thitm`,
//! `b_trapped`, `selftouch`, `mselftouch`, `m_easy_escape_pit`), card H0.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::passes_rocks;
use nethacked_data::monsters::MonsterSize;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DamageType};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::missile::hero::stone_missile;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What [`SimulationWorld::thitm`] hits with (C's `tlev`, `d_override` and
/// `nocorpse`).
#[derive(Debug, Clone, Copy, Default)]
#[allow(dead_code)] // the trap effects' (T1, T2)
pub(crate) struct TrapHit {
    /// The missile's attack level.
    pub tlev: i32,
    /// Not zero: a sure hit of this damage.
    pub d_override: i32,
    /// The trap burns the monster up completely.
    pub nocorpse: bool,
}

impl SimulationWorld {
    /// C `t_missile(otyp, trap)`: the one missile the trap at `trap` throws.
    // C: trap.c t_missile
    #[allow(dead_code)] // the trap effects' (T1)
    pub(crate) fn t_missile(&mut self, otyp: K, _trap: Coord) -> ItemId {
        let otmp = self.mksobj(otyp, true, false);
        let item = &mut self.arena.items[otmp];
        item.quantity = 1;
        item.poisoned = false;
        self.set_own_weight(otmp);
        // C's otmp->ox, oy are the trap's square: an object of the engine has
        // a place only where it lies
        otmp
    }

    /// C `thitm(tlev, mon, obj, d_override, nocorpse)`: a trap, or its
    /// missile `obj`, hits `mon` or misses; the missile that missed lies
    /// there. Whether `mon` died.
    // C: trap.c thitm
    #[allow(dead_code)] // the trap effects' (T1, T2)
    pub(crate) fn thitm(
        &mut self,
        mon: ActorId,
        obj: Option<ItemId>,
        hit: TrapHit,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let at = self.arena.actors[mon].coord;
        let spe = obj.map_or(0, |o| i32::from(self.arena.items[o].enchantment));
        let mut strike =
            hit.d_override != 0 || self.find_mac(mon) + hit.tlev + spe <= self.rnd(20) as i32;
        let mut trapkilled = false;
        let seen = obj.filter(|_| self.cansee(at));
        if !strike {
            if let Some(obj) = seen {
                let (who, what) = (self.monster_view(mon), self.doname(obj));
                say(events, &Messages::almost_hit_by(&who, &what, self.locale));
            }
        } else {
            let harmless = obj.is_some_and(|o| {
                let wobj = self.weapon_obj(o);
                let class = self.arena.items[o].class;
                wobj.is_some_and(|w| stone_missile(w.material, class))
                    && self.mdat(mon).is_some_and(passes_rocks)
            });
            if let Some(obj) = seen {
                let (who, what) = (self.monster_view(mon), self.doname(obj));
                say(
                    events,
                    &Messages::hit_by(&who, &what, harmless, self.locale),
                );
            }
            let mut dam = 1;
            if hit.d_override != 0 {
                dam = hit.d_override;
            } else if let Some(wobj) = obj.and_then(|o| self.weapon_obj(o)) {
                let target = self.weapon_target(&self.arena.actors[mon]);
                dam = self.dmgval(&wobj, &target).max(1);
            }
            if harmless {
                strike = false; // harmless; don't use up the missile
            } else {
                trapkilled = self.thitm_wounds(mon, dam, hit.nocorpse, events);
            }
        }
        match obj {
            Some(obj) if !strike || hit.d_override != 0 => {
                self.place_object_with(obj, at, events);
                self.stackobj(obj, events);
            }
            Some(obj) => self.dealloc_obj(obj),
            None => {}
        }
        trapkilled
    }

    /// `thitm`'s damage. Whether `mon` died.
    // C: trap.c thitm
    fn thitm_wounds(
        &mut self,
        mon: ActorId,
        dam: i32,
        nocorpse: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(dam.max(0) as u32);
        if m.hp > 0 {
            return false;
        }
        let how = match nocorpse {
            true => KilledHow::Disintegrated, // -AD_RBRE
            false => KilledHow::Attack(DamageType::Phys),
        };
        self.monkilled(mon, Some(""), how, events);
        self.arena.actors.get(mon).is_none_or(|m| m.hp == 0)
    }

    /// C `m_easy_escape_pit(mtmp)`: a pit fiend, or a huge monster.
    // C: trap.c m_easy_escape_pit
    #[allow(dead_code)] // trapeffect_pit's (T2) and m_move's (T1)
    pub(crate) fn m_easy_escape_pit(&self, mtmp: ActorId) -> bool {
        self.mdat(mtmp)
            .is_some_and(|d| d.id == Some(M::PIT_FIEND) || d.size >= MonsterSize::Huge)
    }

    /// C `selftouch(arg)`: the hero touches the cockatrice corpse she wields:
    /// "`arg` touch the cockatrice corpse."
    // C: trap.c selftouch
    pub(crate) fn selftouch(&mut self, arg: &str, events: &mut Vec<GameEvent>) {
        if let Some(uwep) = self.uwep() {
            if self.selftouch_with(uwep, arg, events) {
                self.uwepgone(events);
            }
        }
        // Or your secondary weapon, if wielded [hypothetical; we don't allow
        // two-weapon combat when either weapon is a corpse]
        if let Some(uswapwep) = self.uswapwep().filter(|_| self.worn.twoweap) {
            if self.selftouch_with(uswapwep, arg, events) {
                self.uswapwepgone();
            }
        }
    }

    /// `selftouch` of one weapon; whether a hero whose life was saved must
    /// let go of it.
    // C: trap.c selftouch
    fn selftouch_with(&mut self, obj: ItemId, arg: &str, events: &mut Vec<GameEvent>) -> bool {
        if self.petrifying_corpse(obj).is_none() || self.stone_resistance() {
            return false;
        }
        let corpse_pmname = self.obj_pmname_of(obj);
        let line = Messages::touch_the_corpse(arg, &corpse_pmname, self.locale);
        say(events, &line);
        let kbuf = format!("{} corpse", nethacked_i18n::grammar::an(&corpse_pmname));
        self.instapetrify(&kbuf, events);
        // life-saved; unwield the corpse if we can't handle it
        self.worn.uarmg.is_none() && !self.stone_resistance()
    }

    /// C `mselftouch(mon, arg, byplayer)`: `mon` touches the cockatrice
    /// corpse it wields.
    // C: trap.c mselftouch
    #[allow(dead_code)] // newcham's (D2) and the trap effects' (T2)
    pub(crate) fn mselftouch(
        &mut self,
        mon: ActorId,
        arg: Option<&str>,
        byplayer: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(mwep) = self.arena.actors[mon].mon.mw else {
            return;
        };
        if self.petrifying_corpse(mwep).is_none() || self.resists_elem(mon, Prop::StoneRes) {
            return;
        }
        if self.cansee(self.arena.actors[mon].coord) {
            let the = Cxn {
                pfx_the: true,
                ..Cxn::default()
            };
            let (view, corpse) = (self.monster_view(mon), self.corpse_xname(mwep, "", the));
            let line = Messages::mon_touches_corpse(arg, &view, &corpse, self.locale);
            say(events, &line);
        }
        self.minstapetrify(mon, byplayer, events);
        // if life-saved, might not be able to continue wielding
        let alive = self.arena.actors.get(mon).is_some_and(|m| m.hp > 0);
        if alive
            && self.which_armor(mon, WornMask::W_ARMG).is_none()
            && !self.resists_elem(mon, Prop::StoneRes)
        {
            self.mwepgone(mon, events);
        }
    }

    /// C `b_trapped(item, bodypart)`: the booby-trapped `item`, a door or a
    /// tin, goes off in the hero's face; `bodypart` is false for `NO_PART`.
    // C: trap.c b_trapped
    pub(crate) fn b_trapped(&mut self, item: &str, bodypart: bool, events: &mut Vec<GameEvent>) {
        let lvl = self.hero_level_difficulty();
        let dmg = self.rnd((5 + if lvl < 5 { lvl } else { 2 + lvl / 2 }) as u32) as i32;
        // not modelled: Soundeffect(se_kaboom) (M8)
        say(events, &Messages::was_booby_trapped(item, self.locale));
        self.wake_nearby(false, events);
        let n = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(n, Killer::an("explosion"), events);
        self.exercise(Attr::Str, false, events);
        if bodypart {
            self.exercise(Attr::Con, false, events);
        }
        let stunned = self.hero.afflictions.transient.stunned;
        self.make_stunned(stunned + dmg as u32, true, events);
    }
}
